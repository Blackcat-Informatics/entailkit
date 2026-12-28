<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Engine steps with join reservations

A [join](../../architecture/contracts/envelopes.md) pays for each entry in
the fixed lists it needs before it takes them. A join that finds no row
still pays for the lists it opens. The charge follows the caller into
search or maintenance. The engine at
`bddc63de3cc8bfaf9c733f6e9e402d79abf65eda` uses this account.

The fixed examples and budgets below use that revision.
Each combination of input, method, policy and grant runs once where a
journal repeats it for timing. The original studies retain their builds,
observations and verdicts. Their step counts include other differences
between revisions. Use the exact join tests for the isolated cost of a
reservation. A larger bill can leave a question open at a fixed grant.

## Fixed examples

The [reports](controls.txt.xz) sha256:c97bee7a186c0a4f06429e94f0a49100530bd44abc7ddad95445c3c4614f2fc0
start each command with `>`. They omit elapsed time, resident memory and
allocator observations. Counts include the following examples.

| Operation | Steps |
| --- | ---: |
| Investigation on the chain of 16 nodes | 3,642 |
| Cold RDFS materialization of three triples | 130,343 |
| Prefix and resume of that materialization | 23,737 + 108,455 |
| Mutable append trace on the path of eight nodes, public calls | 3,015 |
| Rule closure on the chain of eight nodes, query | 1,250 |
| Convergence on the path of three nodes, uninterrupted | 1,222 |
| Same path, interrupted | 1,330 |
| Batch store study, engine on the binary bulk input | 6,681,911 |
| Derivation forms on the deep input of size 64, evaluation | 35,393 |
| Provenance columns on the deep input of size 128, search before withdrawal | 150,459 |

The rule query needs 1,250 steps to decide both signs. At 1,024 it
decides only opposition. The six snapshots of rule closure, six of
convergence and all 252 edit answers and snapshots of the append traces
agree with the published records. Native and WebAssembly counts agree
for batch storage, derivation forms and provenance columns, including
their controls.

## Budgets in the journals

| Input | Runs | Steps | Runs with an unanswered question |
| --- | ---: | ---: | ---: |
| Indexed readings, tuning | 17,280 | 6,351,943,882 | 11,199 |
| Tuning with a separate resume | 720 | 654,969,794 | 0 |
| Tuning with every reading selected | 180 | 4,161,848,657 | 0 |
| Indexed readings, evaluation | 44,352 | 17,805,067,934 | 27,414 |
| Withdrawal pilot | 242 | 120,959,623 | 228 |
| Withdrawal regimes, file inputs | 2,524 | 414,336,514 | 2,291 |
| Withdrawal regimes, cases stated in words | 12 | 1,698 | 0 |
| Plain entailment, pilot | 240 | 26,379,967 | 0 |
| Plain entailment, evaluation | 1,920 | 207,032,300 | 0 |
| Plain entailment, intersection | 6 | 88,462 | 0 |
| W3C `rdf01` projection | 4 | 11,740 | 0 |
| W3C `rdfs04` projection | 4 | 551,884 | 0 |

- [Indexed readings](indexed.jsonl.xz) sha256:8ad6ebccd0006377964946fc07de7e20d6460d4c67cf4e61fb9ff5d9493b5533
  use the registered judgments of the 684 generated sources. The study
  comparator finds 518,279 agreements, 565,609 open judgments and no
  fault. Of the 11,355 tuning runs and 27,850 evaluation runs that stop,
  156 and 436 respectively still answer every question. The separate
  resumes spend another 525,486,290 steps outside the initial grants.
- [Withdrawals](withdrawal.jsonl.xz) sha256:9db2e6536528dbcc83ae88e02be95a71060317a496e1a740048956f5ea3bc7ba
  cover both arms at each file budget begun by the engine and the
  signed rules for the cases stated in words. Any unanswered question
  counts the run as open. Every decision has checked evidence and
  agrees with the construction, the independent model or the stated
  judgment for that input.
- [Plain entailment](plain.jsonl.xz) sha256:18fd19e68e0fbb0f48b7535ae87e2a50403a2dbf0da5640813a8cc743d13c8bb
  checks complete rows against the path oracle or the W3C projections.
  Each layout spends 2,935 steps on `rdf01` and 137,971 on `rdfs04`.
  The largest pilot costs 443,220 steps. All evaluation cases fit the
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
`4aacd240d9df8df8fe55682bddba0fde29e697df` and OWL RL at
`ae87ed8fac59f81287ca4c739a85c4a28a221c9a` to obtain Git tree
`75ae99a8099994ea55b2b87ba9e867da37479f89`. The checker seeks to
the first possible match when the table has more than 16 rows and
the premise has a fixed leading term. This changes
the checking cost of ordinary rules as well as OWL RL. The comparison
holds the join reservations fixed.

The [fixed examples](prefix-controls.txt.xz) sha256:82742c48fccad264bcf90246317417b555f1455bd8fa5d9790c74297d1e72e77
retain all 252 append answers and snapshots. Seven more grants decide
both signs of the rule query. On the chain of 128 nodes the query takes
17,988 steps instead of 65,735. Grants of 32,768 and 65,536 now suffice.
The other five gains occur on fans of 32 and 128 nodes. Each new
decision agrees with the result at the largest grant. Counts in the
three portable studies still agree between native and WebAssembly.

The [plain runs](prefix-plain.jsonl.xz) sha256:242f6cfe6ae06220ab98d5f79ef489f6842a832ae08fcbf4a2cf6617f4bf62a0
save 43,085,674 steps across 1,734 of 2,174 cases. Only the checking
charge changes. All answers still agree with their oracles. Proof
sizes and the two W3C projections retain their original values.

| Plain input | Runs | Runs with less checking | Total steps |
| --- | ---: | ---: | ---: |
| Pilot | 240 | 192 | 21,421,355 |
| Evaluation | 1,920 | 1,536 | 168,921,772 |
| Intersection | 6 | 6 | 71,928 |

The [indexed runs](prefix-indexed.jsonl.xz) sha256:231d5ea7e2c361574bda697a7eb9d821af5a7b249eae0d23eb0ae9fe27cc5b0f
give 611,427 agreements, 472,461 open judgments and no fault.
At the same ceilings 23,845 runs answer more questions and none
answer fewer. A cheaper check can leave room for another request.
Reading, search and evidence can then spend more steps in that run.
Among 33,635 runs that stop, 521 answer all their questions. Separate
resumes spend 193,823,958 additional steps.

| Indexed input | Runs | Steps | Runs with an unanswered question |
| --- | ---: | ---: | ---: |
| Tuning | 17,280 | 3,736,021,135 | 9,730 |
| Tuning with a separate resume | 720 | 323,307,462 | 0 |
| Tuning with every reading selected | 180 | 328,585,975 | 0 |
| Evaluation | 44,352 | 10,585,003,617 | 23,384 |

To repeat the comparison, use the same build and replay commands
above on the combined tree. For the final file comparison, read
`prefix-controls.txt.xz`, `prefix-plain.jsonl.xz` and
`prefix-indexed.jsonl.xz` from this directory. All 2,778 withdrawal
reports match the original uncompressed file byte for byte.

## Materialization and literal comparison

These runs use the join and timing changes at
`91ff113943983e2f6108172aa5d523d319a75e6a` together with OWL RL at
`67ec6d98ee49d8b8201743510de97119f7b75b7d`. The combined Git tree is
`0c7d3a08aa6b4aed6175e2d12d96247655e12df4`. Build that tree in release
mode with `RUSTFLAGS=-Dwarnings` and the compiler above. The host runs
Linux 7.3.8 on an AMD Ryzen AI Max+ 395 with 32 logical CPUs and
98,487,696 KiB of memory. Run each study's commands in order, once
per case. Times and resident peaks can vary between runs.

The [materializations](materializations.txt) sha256:eacab5007f7fc31d8d1e5d9ef68587d6e6d26a3c78612f5c85fb6e14959b52b3
follow the [peak study](../peaks-of-a-materialization/README.md).
The seven RDF and RDFS runs precede the 18 probes around their peaks
and the three OWL RL enterprise inputs. Compared with the study,
each completed RDF search costs 216 more steps and each completed
RDFS search costs 5,575 more. The OWL RL control takes 755,243 search
steps, an increase of 25,697. Each warm run spends zero search steps
and returns the same checked triples as its cold run.

| OWL RL input triples | Cold outcome | Peak held (bytes) | Peak RSS (KiB) | Cold call (ns) |
| ---: | --- | ---: | ---: | ---: |
| 1,024 | Checked | 42,475,731 | 43,860 | 257,197,134 |
| 1,019,572 | Reading limit | 980,811,671 | 959,640 | 2,713,033,506 |
| 10,000,000 | Reading limit | 1,025,434,579 | 2,527,956 | 2,727,056,915 |

The engine has 1 GiB and the process has 6 GiB of address space.
The peak held counts engine reservations. Peak RSS covers the process,
including the input and any later probes. The clock measures only the
first `Engine::materialize` call. The two larger inputs stop before
search and return no triples or certificate. Their times measure the
cost of reaching the limit. Neither has a final store or warm run.

The [literal runs](literals.tsv) sha256:0ce429984df0f4b85a550751e495da889e17142bf35d2eb26c48f0656ebc9200
follow the [comparison study](../literal-comparison/README.md).
The ten D runs include four probes one byte below the peak. Each
search costs 36 more steps. Of the nine OWL RL runs, distinct values
at 1,000 and 10,000 literals cost 24,983 more steps for a closure
and 25,413 more for a checked clash. Shared values reach the join
limit at both sizes. All three OWL RL inputs at 100,000 literals
stop during reading. The outcomes, peak facts, proof sizes and
accounted peaks agree with the study.
