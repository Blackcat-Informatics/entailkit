<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Package releases

The [release workflow](../.github/workflows/release.yml) runs only on
manual dispatch. It ships one version to four destinations.

| Destination | Source | Contents |
| --- | --- | --- |
| crates.io | The library packages under `crates/` | The `entailkit` library and each workspace library it depends on |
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

## What a release requires

Whatever the target, a run that publishes meets these conditions before it
attests or uploads anything.

- **Source** – The run starts from the tag `v<version>`, and the tagged
  commit is on `main`.
- **Changelog** – `CHANGELOG.md` has no `## Unreleased` heading.
- **CI** – The latest [Rust workflow](../.github/workflows/rust.yml) run
  for the push of that commit to `main` succeeded. Both `Portable checks
  and release tests` and `Build with the minimum supported Rust version`
  must have run and passed. A change to documents alone skips both jobs
  and cannot qualify for release. A pull request can change its own
  workflow, so only the push to `main` counts. Tag the last commit of
  a push that ran both builds.
- **Files** – The build jobs produce exactly the expected files, each
  once. `tools/release.py` names them. A missing or unexpected file stops
  the run.
- **Registries** – No file that crates.io, npm or PyPI holds at this
  version differs from the built file.
- **Published GitHub release** – If the tag has one, no crate, npm or
  Python file in it differs from the built file.

Each registry job then runs in the `release` environment. The GitHub
job runs there only where GitHub is the one target. The environment asks
for no approval, so a job uploads as soon as its checks pass. Each job
repeats the last two checks before it uploads, because a rerun job can
follow another run.

Only the `github` job reads a draft release, and only it compares the
command archives and the bill of materials with an existing release. It
runs last, after every registry job that the target selects has succeeded.
A fault that only this job finds stops the GitHub release and no registry
upload.

The files that pass form one set with their digests in `SHA256SUMS`.
Every destination receives its files from that set, and each publishing
job first checks the set against `SHA256SUMS`.

## Configure trusted publishing

Create the GitHub environment `release`. Restrict deployments to tags
matching `v*` and set no required reviewer. Review the workflow at the
selected tag before dispatching a release. A dispatch uses the workflow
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

Only the `attest` job and the jobs that publish to a registry request
OpenID Connect tokens. Keep registry credentials out of GitHub secrets.

## Rehearse

Set the same three-part version in the root workspace, each internal
entry of its dependency table, `bindings/js/package.json`,
`bindings/js/index.js`, `bindings/python/pyproject.toml`, the Python
module and `CITATION.cff`. Make it the first second-level heading of
`CHANGELOG.md`, as in `## 0.1.1`. `make policy` runs
`python3 -B tools/release.py`, which fails when they differ, when a crate
does not inherit the version or when a library names an internal
dependency that the registry would not receive.

Between two releases, `CHANGELOG.md` can open with `## Unreleased`
directly above the heading of the current version. Record each change
there that a caller must know, such as a changed interface or a changed
identity. For a release, replace that heading with the new version. The
release workflow runs `python3 -B tools/release.py --publish` before it
builds a package, and that check fails while the heading is there. A
rehearsal from a branch accepts it.

Declare an internal dependency by its path and the release version. Give
each `thin-rust-` foundation package only a crates.io version and
`default-features = false`. Workspace members inherit both kinds of
dependency. The release check rejects source overrides through `patch`
or `replace` and features that enable a foundation package's features.
It requires the allow list in
`deny.toml` to contain exactly the workspace members and the foundation
packages of the workspace table. An empty list would turn off the
restriction in `cargo deny`. Dispatch the rehearsal on the merged commit.

```sh
gh workflow run release.yml --ref main -f publish=false
```

The rehearsal verifies the crates with `cargo publish --dry-run`, builds
the npm archive and the Python distributions, installs both and compares
their versions, and rehearses both uploads. It builds the command for
every target and runs it where the runner can. It then collects the
expected files. Whatever the target, it stops when a registry or a
published GitHub release holds one of the packages at this version with
other contents. A rehearsal on a branch records no attestation. A
rehearsal never tests live publisher credentials.

## Bill of materials and attestations

The workflow describes the source tree in an SPDX 2.3 document,
`entailkit.spdx.json`. A run from the release tag records two GitHub
attestations for every release file: build provenance, and the bill of
materials. The files are the crate archives, the npm archive, the Python
distributions, the command archives and the bill of materials.
`SHA256SUMS` lists their digests. Only a run that passes the source
and CI conditions attests, with or without `publish`.

Cargo uploads only what it packages itself, so the crates.io job packages
the crates again and publishes only when every digest is in `SHA256SUMS`.
npm adds its own provenance statement and PyPI its own attestations.

Verify a downloaded file with the GitHub CLI. Name both the workflow and
the tag, because a run of another workflow or on a branch can attest any
file.

```sh
gh attestation verify entailkit-0.1.1-x86_64-unknown-linux-musl.tar.gz \
  --repo Blackcat-Informatics/entailkit \
  --signer-workflow Blackcat-Informatics/entailkit/.github/workflows/release.yml \
  --source-ref refs/tags/v0.1.1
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

Select `all`, `rust`, `npm`, `pypi` or `github` as the target. A
dispatched run publishes without a further approval: each registry job
of the target uploads when the `packages` and `attest` jobs have passed,
and the GitHub job follows them. The release authorization is therefore
the one gate. Push no release tag and dispatch no publishing run without
it, and read before the dispatch that the tag names the reviewed commit.
Never move a release tag or replace a published version.

## After the upload

Each publishing job ends by comparing what its destination serves with
what was built.

- **crates.io, npm and PyPI** – The digest that the registry states for
  each file equals the digest of the built file. A registry can list an
  upload late, so the job asks again for ten minutes before it fails.
- **GitHub** – The job downloads every file of the release and compares
  the contents. The release stays a draft until this comparison passes,
  and the job repeats it on the published release.

A published GitHub release and its files cannot change.

## Finish a stopped release

Fix the cause and rerun the failed jobs of the same run, which use the
files that run built. Do not rerun all jobs, because that builds the files
again. A repeated job uploads only what its destination lacks. It stops at
a file with other contents, and at a file the release does not expect.

On GitHub, a run completes only a draft, where it also replaces an
incomplete upload. If the draft holds other contents, rerun the run that
made it. If that run can no longer complete it, delete the draft and run
again. The `github` job accepts a published release that serves every built
file, and stops at any other. A new run builds the command archives again,
and their contents differ, so it stops at a release that an earlier run
completed. Keep that release. Answer a wrong published release with a new
version. Release a new version too if the source must change.

A second run for another destination also builds the files again, and
stops if a package differs from one already published. Select `all` to
send the files of one run everywhere.
