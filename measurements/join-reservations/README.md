<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Engine steps with join reservations

A [join](../../architecture/contracts/envelopes.md) pays for each entry in
the fixed lists it needs before it takes them. A join that finds no row
still pays for the lists it opens. The charge follows the caller into
search or maintenance. The engine at
`0023b42f2de275fd2092b0b4dfd00c044780e8a4` uses this account.

The fixed examples and budgets below use that revision.
Each combination of input, method, policy and grant runs once where a
journal repeats it for timing. The original studies retain their builds,
observations and verdicts. Their step counts include other differences
between revisions. Use the exact join tests for the isolated cost of a
reservation. A larger bill can leave a question open at a fixed grant.

## Fixed examples

The [reports](controls.txt.xz) sha256:a56f91a9766017cf6758d163dc3bd2516930a157295847e4116a2823d1b9989a
start each command with `>`. They omit elapsed time, resident memory and
allocator observations. Counts include the following examples.

| Operation | Steps |
| --- | ---: |
| Investigation on the chain of 16 nodes | 3,720 |
| Cold RDFS materialization of three triples | 130,919 |
| Prefix and resume of that materialization | 24,313 + 108,455 |
| Mutable append trace on the path of eight nodes, public calls | 3,051 |
| Rule closure on the chain of eight nodes, query | 1,282 |
| Convergence on the path of three nodes, uninterrupted | 1,234 |
| Same path, interrupted | 1,342 |
| Batch store study, engine on the binary bulk input | 6,681,969 |
| Derivation forms on the deep input of size 64, evaluation | 35,711 |
| Provenance columns on the deep input of size 128, search before withdrawal | 151,097 |

The rule query needs 1,282 steps to decide both signs. At 1,024 it
decides only opposition. The six snapshots of rule closure, six of
convergence and all 252 edit answers and snapshots of the append traces
agree with the published records. Native and WebAssembly counts agree
for batch storage, derivation forms and provenance columns, including
their controls.

## Budgets in the journals

| Input | Runs | Steps | Runs with an unanswered question |
| --- | ---: | ---: | ---: |
| Indexed readings, tuning | 17,280 | 6,360,647,880 | 11,203 |
| Tuning with a separate resume | 720 | 656,189,087 | 0 |
| Tuning with every reading selected | 180 | 4,162,213,937 | 0 |
| Indexed readings, evaluation | 44,352 | 17,829,417,365 | 27,424 |
| Withdrawal pilot | 242 | 120,987,285 | 228 |
| Withdrawal regimes, file inputs | 2,524 | 417,777,193 | 2,291 |
| Withdrawal regimes, cases stated in words | 12 | 1,722 | 0 |
| Plain entailment, pilot | 240 | 26,706,859 | 0 |
| Plain entailment, evaluation | 1,920 | 209,682,424 | 0 |
| Plain entailment, intersection | 6 | 89,598 | 0 |
| W3C `rdf01` projection | 4 | 11,860 | 0 |
| W3C `rdfs04` projection | 4 | 554,180 | 0 |

- [Indexed readings](indexed.jsonl.xz) sha256:d0ac9505af9161d75c0ab9ed5bef4a6b0578265ef143b38e072542055171ead2
  use the registered judgments of the 684 generated sources. The study
  comparator finds 518,001 agreements, 565,887 open judgments and no
  fault. Of the 11,361 tuning runs and 27,862 evaluation runs that stop,
  158 and 438 respectively still answer every question. The separate
  resumes spend another 525,486,290 steps outside the initial grants.
- [Withdrawals](withdrawal.jsonl.xz) sha256:c8b24e1e61d3c541f37bfbd2211cb9c6df9bb8150c85c255f543ce34d872ea08
  cover both arms at each file budget begun by the engine and the
  signed rules for the cases stated in words. Any unanswered question
  counts the run as open. Every decision has checked evidence and
  agrees with the construction, the independent model or the stated
  judgment for that input.
- [Plain entailment](plain.jsonl.xz) sha256:e02709c74c6dfbf133988c26e48576566b49986a58c2d5b0dceee8bb2fe45475
  checks complete rows against the path oracle or the W3C projections.
  Each layout spends 2,965 steps on `rdf01` and 138,545 on `rdfs04`.
  The largest pilot costs 445,956 steps. All evaluation cases fit the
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

## Checking with a fixed prefix

Combine the join study at
`0023b42f2de275fd2092b0b4dfd00c044780e8a4` and OWL RL at
`f35193015b573be0435fca5dda7d7bf2bf74b6b2` to obtain Git tree
`66b6d6a305b3256667d0ca69ee9ebb3d47110c33`. The checker seeks to
the first possible match when the table has more than 16 rows and
the premise has a fixed leading term. This changes
the checking cost of ordinary rules as well as OWL RL. The comparison
holds the join reservations fixed.

The [fixed examples](prefix-controls.txt.xz) sha256:ee1e1941e2e0d5b615297631e55fb781609f5f129edab636040086732c2e7229
retain all 252 append answers and snapshots. Seven more grants decide
both signs of the rule query. On the chain of 128 nodes the query takes
18,500 steps instead of 66,247. Grants of 32,768 and 65,536 now suffice.
The other five gains occur on fans of 32 and 128 nodes. Each new
decision agrees with the result at the largest grant. Counts in the
three portable studies still agree between native and WebAssembly.

The [plain runs](prefix-plain.jsonl.xz) sha256:f72dc89bb46e1aaebdfad9eaca638a8bc7620760fcabcb7e95591ff453915f33
save 43,085,674 steps across 1,734 of 2,174 cases. Only the checking
charge changes. All answers still agree with their oracles. Proof
sizes and the two W3C projections retain their original values.

| Plain input | Runs | Runs with less checking | Total steps |
| --- | ---: | ---: | ---: |
| Pilot | 240 | 192 | 21,748,247 |
| Evaluation | 1,920 | 1,536 | 171,571,896 |
| Intersection | 6 | 6 | 73,064 |

The [indexed runs](prefix-indexed.jsonl.xz) sha256:684f3efa55302293b05f25d5ac88aaf28c5ddd3005379ff54ab16729242227f1
give 610,897 agreements, 472,991 open judgments and no fault.
At the same ceilings 23,826 runs answer more questions and none
answer fewer. A cheaper check can leave room for another request.
Reading, search and evidence can then spend more steps in that run.
Among 33,667 runs that stop, 519 answer all their questions. Separate
resumes spend 193,823,958 additional steps.

| Indexed input | Runs | Steps | Runs with an unanswered question |
| --- | ---: | ---: | ---: |
| Tuning | 17,280 | 3,747,254,413 | 9,736 |
| Tuning with a separate resume | 720 | 324,526,755 | 0 |
| Tuning with every reading selected | 180 | 328,951,255 | 0 |
| Evaluation | 44,352 | 10,616,407,382 | 23,412 |

To repeat the comparison, use the same build and replay commands
above on the combined tree. For the final file comparison, read
`prefix-controls.txt.xz`, `prefix-plain.jsonl.xz` and
`prefix-indexed.jsonl.xz` from this directory. All 2,778 withdrawal
reports match the original uncompressed file byte for byte.

## Materialization and literal comparison

These runs use the join reservations at
`0023b42f2de275fd2092b0b4dfd00c044780e8a4` together with OWL RL at
`f35193015b573be0435fca5dda7d7bf2bf74b6b2`. The combined Git tree is
`66b6d6a305b3256667d0ca69ee9ebb3d47110c33`. Build that tree in release
mode with `RUSTFLAGS=-Dwarnings` and the compiler above. The host runs
Linux 7.3.8 on an AMD Ryzen AI Max+ 395 with 32 logical CPUs and
98,487,696 KiB of memory. Run each study's commands in order, once
per case. Times and resident peaks can vary between runs.

The [materializations](materializations.txt) sha256:d0b6e5fe52e07dec3916c803e023c30e9bd7ed3ad55a0651c54e3c665f6eb99d
follow the [peak study](../peaks-of-a-materialization/README.md).
The seven RDF and RDFS runs precede the 18 probes around their peaks
and the three OWL RL enterprise inputs. Compared with the study,
each completed RDF search costs 246 more steps and each completed
RDFS search costs 6,151 more. The OWL RL control takes 758,713 search
steps, an increase of 29,167. Each warm run spends zero search steps
and returns the same checked triples as its cold run.

| OWL RL input triples | Cold outcome | Peak held (bytes) | Peak RSS (KiB) | Cold call (ns) |
| ---: | --- | ---: | ---: | ---: |
| 1,024 | Checked | 42,475,731 | 43,576 | 229,579,614 |
| 1,019,572 | Reading limit | 980,811,671 | 958,840 | 3,113,777,701 |
| 10,000,000 | Reading limit | 1,025,434,579 | 2,527,440 | 3,065,407,527 |

The engine has 1 GiB and the process has 6 GiB of address space.
The peak held counts engine reservations. Peak RSS covers the process,
including the input and any later probes. The clock measures only the
first `Engine::materialize` call. The two larger inputs stop before
search and return no triples or certificate. Their times measure the
cost of reaching the limit. Neither has a final store or warm run.

The [literal runs](literals.tsv) sha256:a57a783cb816d1da5a53c188f8de8b0fd49028135febb66e39ad99418d2c25ac
follow the [comparison study](../literal-comparison/README.md).
The ten D runs include four probes one byte below the peak. Each
search costs 42 more steps. Of the nine OWL RL runs, distinct values
at 1,000 and 10,000 literals cost 28,435 more steps for a closure
and 28,874 more for a checked clash. Shared values reach the join
limit at both sizes. All three OWL RL inputs at 100,000 literals
stop during reading. The outcomes, peak facts, proof sizes and
accounted peaks agree with the study.
