<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Engine steps with join reservations

A [join](../../architecture/contracts/envelopes.md) pays for each entry in
the fixed lists it needs before it takes them. A join that finds no row
still pays for the lists it opens. The charge follows the caller into
search or maintenance. The engine at
`11ea12c44f69f4926f08ffa4287c7fc25b26f065` uses this account.

The fixed examples and budgets below use that revision.
Each combination of input, method, policy and grant runs once where a
journal repeats it for timing. Use the exact join tests for the isolated
cost of a reservation. A larger bill can leave a question open at a fixed
grant.

## Fixed examples

The [reports](controls.txt.xz) sha256:c3b0b417cea33c6a593eac36347f913803580de8c9628b9e74df8ec52337ce66
start each command with `>`. They omit elapsed time, resident memory and
allocator observations. Counts include the following examples.

| Operation | Steps |
| --- | ---: |
| Investigation on the chain of 16 nodes | 3,715 |
| Cold RDFS materialization of three triples | 130,418 |
| Prefix and resume of that materialization | 23,812 + 108,455 |
| Mutable append trace on the path of eight nodes, public calls | 3,043 |
| Rule closure on the chain of eight nodes, query | 1,278 |
| Convergence on the path of three nodes, uninterrupted | 1,230 |
| Same path, interrupted | 1,338 |
| Batch store study, engine on the binary bulk input | 6,681,964 |
| Derivation forms on the deep input of size 64, evaluation | 35,706 |
| Provenance columns on the deep input of size 128, search before withdrawal | 151,092 |

The rule query needs 1,278 steps to decide both signs. At 1,024 it
decides only opposition. Every snapshot of rule closure, convergence and
the append traces, and every settled edit answer, is the same in each
report. Native and WebAssembly counts agree for batch storage, derivation
forms and provenance columns, including their controls.

## Budgets in the journals

| Input | Runs | Steps | Runs with an unanswered question |
| --- | ---: | ---: | ---: |
| Indexed readings, tuning | 17,280 | 3,744,942,869 | 9,735 |
| Tuning with a separate resume | 720 | 324,296,943 | 0 |
| Tuning with every reading selected | 180 | 328,892,863 | 0 |
| Indexed readings, evaluation | 44,352 | 10,610,044,603 | 23,406 |
| Withdrawal pilot | 242 | 120,987,285 | 228 |
| Withdrawal regimes, file inputs | 2,524 | 416,068,903 | 2,291 |
| Withdrawal regimes, cases stated in words | 12 | 1,719 | 0 |
| Plain entailment, pilot | 240 | 21,466,860 | 0 |
| Plain entailment, evaluation | 1,920 | 169,286,152 | 0 |
| Plain entailment, intersection | 6 | 72,098 | 0 |
| W3C `rdf01` projection | 4 | 11,756 | 0 |
| W3C `rdfs04` projection | 4 | 552,144 | 0 |

- [Indexed readings](indexed.jsonl.xz) sha256:84683b5a7575a8ceaaf26aeb38f3bcc6bb2a106d80bc5aa7827a042cd06fbc2f
  use the registered judgments of the 684 generated sources. The study
  comparator finds 610,998 agreements, 472,890 open judgments and no
  fault. Of the 9,893 tuning runs and 23,771 evaluation runs that stop,
  158 and 365 respectively still answer every question. The separate
  resumes spend another 193,823,958 steps outside the initial grants.
- [Withdrawals](withdrawal.jsonl.xz) sha256:88455bfa2c3a2325d88c28c258edf2d59a4e54e56a6f12f4fa66adcaafc774dc
  cover both arms at each file budget begun by the engine and the
  signed rules for the cases stated in words. Any unanswered question
  counts the run as open. Every decision has checked evidence and
  agrees with the construction, the independent model or the stated
  judgment for that input.
- [Plain entailment](plain.jsonl.xz) sha256:562dc52ab9ef659c21970535a972068cd6e76fd899939943a8346404887e8a5d
  checks complete rows against the path oracle or the W3C projections.
  Each layout spends 2,939 steps on `rdf01` and 138,036 on `rdfs04`.
  The largest pilot costs 326,664 steps. All evaluation cases fit the
  registered grant of 524,288 steps.

## Reproduce the fixed examples and budgets

Use the engine revision above with this directory on Linux x86-64.
The runs use Rust `1.103.0-nightly (47a8f579a 2026-12-20)`, Python 3.13.5
and Node `v27.0.0-alpha.0.5.0`. Set `FIXTURES` to the directory of the
[plain entailment release comparison](../plain-entailment/README.md#release-comparison).
Its harness checks all six fixture digests and needs access to user
instruction and cycle counters on CPU 5. Only the EntailKit programs
run here. Run from the repository root.

```sh
set -eu
export RUSTFLAGS=-Dwarnings
study=measurements/join-reservations
out=$(mktemp -d)
portable="batch-store-against-rows derivation-forms provenance-columns"
for name in $portable allocations-of-an-investigation append-only \
    convergence indexed-readings plain-entailment rule-closure \
    withdrawal-pilot withdrawal-regimes
do
    cargo build --locked --release --bins --target-dir "$PWD/target" \
        --manifest-path "measurements/$name/Cargo.toml"
done
cargo build --locked --release --example materialization --target-dir "$PWD/target" \
    --manifest-path measurements/allocations-of-an-investigation/Cargo.toml
for name in $portable
do
    cargo build --locked --release --target wasm32-wasip1 --target-dir "$PWD/target" \
        --manifest-path "measurements/$name/Cargo.toml"
done
bin="$PWD/target/release"
python3 -B "$study/controls.py" "$PWD/target" > "$out/controls.txt"
INDEXED_READINGS="$bin/indexed-readings" python3 -B "$study/indexed.py" > "$out/indexed.jsonl"
python3 -B "$study/plain.py" "$bin/plain-entailment" "$FIXTURES" > "$out/plain.jsonl"
python3 -B "$study/withdrawal.py" "$bin" > "$out/withdrawal.jsonl"
for name in controls.txt indexed.jsonl plain.jsonl withdrawal.jsonl
do
    xz -dc "$study/$name.xz" > "$out/expected"
    cmp "$out/expected" "$out/$name"
done
```
