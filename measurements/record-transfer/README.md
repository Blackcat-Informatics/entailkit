<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# What can a lossy view establish about its source?

Repeat the [four inspection operations](../../architecture/research/experiments.md#transfer-and-composition)
on ordinary records. Each investigation has one finite semantics, one
domain and an aggregate grant. The other three arms would run the same
logic and are recorded as missing. Each comparison pairs methods on
the same inputs and questions. A domain is one origin. Repeated views
and edits do not provide independent samples.

## Source and view

| Domain | Visible view | First dropped field | Second dropped field |
| --- | --- | --- | --- |
| Pair | First coordinate, 0 or 1 | Second coordinate, 0 through 2 | None |
| Pressure | Systolic and diastolic magnitudes in mmHg | Component order | Device |
| Population | Dimensionless quantity | Rank | Calendar year |

Every request considers the displayed view and a negative control
with its first magnitude increased by one. The finite membership test
uses exact forward equality. A known dropped field alone excludes no
choice. An unknown loss model stops admission.

The pair implements `get(x,y) = x` and `put(v,(x,y)) = (v,y)`.
Two records can agree on the first coordinate. Updating a prior retains
its second coordinate and cannot recover that coordinate from the view.

The pressure example is a synthetic finite version of the
[editable measurement](../../architecture/domains/correspondence.md#consumers).
It makes no claim about an installed openEHR adapter. The prior contains
systolic 120 and diastolic 80. The editable values are 120 or 124 and
80 or 82 respectively. An edit selects the component by code and
preserves its label and unit, physical order, observation frame, posture
and clinic and device provenance. Device 0 uses systolic first and
device 1 uses diastolic first. Devices 2 and 3 allow either order.
Devices 0 and 1 record sitting, the others standing. These correlations
leave six possible records per view. The update controls exercise
GetPut, PutGet and PutPut, including reversed order.

### Population sample

Use the [structured data of Wikidata](https://www.wikidata.org/wiki/Wikidata:Licensing)
under CC0. The [source revision](https://www.wikidata.org/wiki/Special:EntityData/Q64.json?revision=2588324191)
has SHA-256 `90bea8d6afdd27fd5a232b93338b60e10571f5f8ec7db4fb2b5e61b8674b5c23`.
The [extract](berlin.json) has SHA-256
`4a769d7fd5ecaf484c0086ddce65defa0c59a11bbd254f3348acf12ff7ddb92a`.
Run `python3 -B extract.py "$SOURCE"` on that revision to reproduce it.

Take the first eligible population statement by identifier per year.
Keep its quantity from P1082, rank and the year of its single Gregorian
P585 value at year precision or finer. Retain statement identities
for scoring. Omit references, labels and other metadata. No conclusion
covers dates within the year or the rest of the entity.

The public projection takes the distinct quantities in numeric order.
For each admit normal, preferred and deprecated rank independently of
each year from 2018 through 2025. There are 24 choices per quantity.
Search receives six quantities. The quantity 3,644,826 occurs in two
held statements and contributes one view. Its two identities contribute
separately to the seven held records in the recovery check. No original
identifier, rank or qualifier reaches a candidate method or supplies
an audit condition.

### Hypothetical audits

Ask four questions of the source family for each view. Condition 0
has no complement. Conditions 1 through 3 fix each possible value of
the first dropped field in order. For pressure the last condition fixes
device 3 instead. These hypothetical audits are independent of the
originals. Each proof binds mapping edition 1, context 1, domain, visible
values, condition, field and value. A stale, absent or repeated
complement cannot justify a different request.

Score recovery from the complete unconditioned inverse alone. Count
membership of each held record and unique identification separately.
Use all six source pairs, all 24 synthetic pressure records and the
seven distinct held statements. A checked family can contain every
held source while identifying none uniquely.

## Operations

The four records retain the original grids and thresholds. Grants are
steps of this study, independent of the price of a field inspection.
An early grant can already settle a smaller domain.

| Record | Operating point | Comparison at complete coverage |
| --- | ---: | --- |
| Family | 16,384 | Shared diagrams against separate diagrams |
| Exclusions | 262,144 | All three pruning rules against none |
| Certainty | 4,194,304 | Shared against separate proof for each layout |
| Inspection | 282,624 | Shared bound against shared price scan |

1. **Family.** Give every cheapest minimal assignment of dropped
   fields that identifies each source in its family. Each field costs
   one. Return the complete preimage as a separate judgment. Compare
   full product filtering, positive supports joined by field constraints
   and a reduced ordered Boolean diagram. Compare a fresh index per request
   with one shared across all eight requests per view. Cache membership
   by condition and retain diagram nodes between conditions. Check each
   proof afresh. A further control resets the index after each pair of
   requests, on the same queries. A separate in-memory
   [SQL inverse](inverse.sql) using SQLite 3.49.1 with default settings
   submits each family for verification.
2. **Exclusions.** Compare all eight subsets of complement C, invariant I
   and forward law L. Test enabled rules in that order. A mismatched
   complement, a disallowed order and device pair, or a mismatched
   visible magnitude can each exclude a candidate. Turning off a rule
   retains its constraint in full replay. Count applications avoided,
   probes and checking cost.
3. **Certainty.** Let A and B mean that the first and second dropped
   coordinates are zero. The absent pair coordinate has the sole value
   zero. Ask whether every member satisfies A, its negation, B, its
   negation, excluded middle for A, noncontradiction for A, B implies
   A, and A equivalent to B. Check all 64 positions, including padding,
   for a membership set and the two restricted extensions. Compare
   member replay, a finite standpoint and a reduced decision diagram.
   Share the checked family across the formulas or verify it afresh.
4. **Inspection.** Each full record predicts a single value per field.
   The visible view costs zero to reread. Posture costs one where
   available. Each dropped field costs two. Disallow every other
   observation. Test complete images, two-record overlap witnesses,
   checked alphabet bounds and [split-in-half ordering](https://arxiv.org/abs/1711.05508).
   Minimize imbalance over the binary partitions and break ties by
   price and field order. Share prediction tables only within a view.
   A recommendation grants no authority to inspect. Certify every
   tied minimum or the absence of any separating field. A unique
   survivor needs no inspection. An interrupted incumbent earns no
   definitive credit.

The prediction for each comparison requires at most 90% of the reference
net user instructions at the same complete verified coverage in every
domain. Publish the individual ratios and failures. Keep the references
regardless of the outcome. The domains support descriptive comparisons
only. A result confined to inspection messages gives no evidence of
transfer to these mappings.

## Evidence and accounting

The executable receives only a domain, the ordered visible views, a method
and a budget. Each candidate position uses the second dropped field as
the fastest coordinate. The alternate view follows the complete target
product. A family lists positions in increasing order. Its inverse
answer is a 64-bit mask. The explanation answer gives four masks, for
the empty assignment, first field, second field and both. The exclusion
proof records a hit, miss or checked reason for every position. Its
answer sets one bit per excluded position. A certainty answer gives
the first counterexample or 255. Inspection
receipts give a complete prediction column, two colliding positions or
a bound. The answer gives status, lower price, upper price and known
winner mask. Status 0 leaves a question open, 1 certifies all minima,
2 proves impossibility and 3 marks a unique source.

Each packet starts with seven little-endian 32-bit words for setup,
search, full applications, proof logging, checking, delivery and unused
grant. Four bytes give operation, method, reuse and stop status. Mode 0
uses separate work, mode 1 shares and mode 2 limits family reuse to a
single condition. Each frame has a 14-byte binding, a question byte,
two-byte proof length, proof, one-byte answer length and answer.
The binding includes both visible values as 32-bit words. The ledger charges one status delivery
in advance. It includes work abandoned on a stop.

The audit reconstructs outcomes from an independent exhaustive product
and checks every delivered proof and answer. It derives the exact charge
vector for a complete batch and the required minimum for a stopped
prefix. It checks exact delivery and grant conservation in both. The
audit cannot reconstruct unfinished work that left no receipt.
Moving a search step into the unused grant of a complete record fails
the audit. Timing and hardware counters measure costs beyond the fixed
logical charges. A zero-batch load reads the same public arguments.

## Reproduction

Run in this directory. The package uses stable Rust features and has no
dependencies. The checks need no network, outside solver or clinical
system. The four manifests register the build, inputs, grids, run order
and acceptance criteria.

```sh
set -eu
export RUSTFLAGS=-Dwarnings
cargo test --release --locked
cargo build --release --locked
for file in case-*.json
do
    python3 -B ../../tools/score.py check "$file"
done
python3 -B study.py check
```

A new series requires the registered Linux host and build, CPU 7 in
performance mode and unmultiplexed user instruction and cycle counters.
Allow 15 seconds and 512 MiB per invocation. Reserve 32 MiB for the
series and several minutes for the invocations. The counter file lives
in a temporary directory removed on exit. Use a new output path.

```sh
set -eu
python3 -B study.py measure fresh.jsonl
xz -k fresh.jsonl
python3 -B study.py report fresh.jsonl.xz
```

## Results on ordinary records

**The inspection bound misses the target on pairs.** It saves 8.5%
of the shared scan's instructions there, short of the required 10%.
It saves 30.5% on pressure and 50.5% on population. The other three
comparisons meet the threshold in all three domains.

Each ratio divides the candidate's median net instructions by the
specified reference at equal complete coverage. Each domain must
reach 0.90 or less. The measurements describe two synthetic domains
and the population statements of one item. They support no population
interval or change of default.

| Comparison | Pair | Pressure | Population |
| --- | ---: | ---: | ---: |
| Family, eight requests with shared diagrams over separate diagrams | 0.785 | 0.770 | 0.786 |
| Exclusions, CIL over none | 0.895 | 0.816 | 0.846 |
| Certainty, shared replay over separate replay | 0.389 | 0.319 | 0.235 |
| Certainty, shared standpoint over separate standpoint | 0.335 | 0.292 | 0.236 |
| Certainty, shared diagram over separate diagram | 0.214 | 0.196 | 0.178 |
| Inspection, shared bound over shared scan | **0.915** | 0.695 | 0.495 |

Sharing a family diagram saves work against rebuilding it. Restricting
that reuse to two requests costs even less in all three domains. The
lowest separate cost comes from filtering on pairs and labels on the
other two domains. Each beats even the cheaper diagrams. The
[inspection source](../joint-relation/README.md#results-on-the-inspection-source)
misses the diagram threshold. The effect depends on the source.

Using CIL avoids 36 of 48 full applications on pairs, 200 of 256 on
pressure and 864 of 1,152 on population. Dropping the invariant probe
saves another 1.4%, 0.8% and 2.3% respectively. Full replay still
enforces the invariant. Dropping either other probe costs more in
each domain. For certainty, shared replay costs the fewest instructions
in each domain. For inspection, split ordering costs more than its
corresponding scan with either prediction policy throughout.

### Coverage and recovery

At the cap each method settles each requested judgment. The family
count includes one explanation and one complete inverse per condition.
Each exclusion judgment covers every candidate. A refutation gives the
first counterexample. A unique survivor needs no test.

| Domain | Family | Exclusions | Universal | Refuted | Minima | Impossible | Unique survivor |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Pair | 16 | 8 | 34 | 30 | 2 | 0 | 6 |
| Pressure | 32 | 16 | 68 | 60 | 12 | 4 | 0 |
| Population | 48 | 24 | 72 | 120 | 18 | 6 | 0 |

The unconditioned inverses contain all six held pairs, all 24 pressure
records and all seven population statements. **None is uniquely
recoverable from its view.** Each population view admits 24 rank and
year combinations. Inspecting either field alone leaves multiple
sources. Once a hypothetical audit fixes the rank, inspecting the year
identifies the remaining source. No minimum in this sample has a tie.

### Paired costs

The [retained series](results.jsonl.xz) has SHA-256
`99e43e0f210c94953dcad71f757b9890f74b16102cefa4605e8c2c435fbe1c04`.
All 999 paired records pass the independent audit. Of these, 221 stop
early. No interrupted result gives a feasible field with an unresolved
minimum. Run the following command to check every receipt and print
the delivery counts for every grant, the charges at the cap, all
sharing comparisons and the costs of removing each exclusion.

```sh
python3 -B study.py report results.jsonl.xz
```

Each cell gives **net instructions / microseconds / peak KiB** at
the registered cap. The first two numbers are medians per batch over
three runs. Only instructions subtract the paired load. The third is
the largest resident peak of the three processes. Other builds ran on
the host. The short elapsed times vary with scheduling.

| Operation | Method | Reuse | Pair | Pressure | Population |
| --- | --- | --- | ---: | ---: | ---: |
| Family | Filter | Separate | 20,296 / 3.0 / 2664 | 80,353 / 5.9 / 2652 | 267,742 / 21.3 / 2656 |
| Family | Filter | Shared | 19,286 / 2.5 / 2664 | 74,969 / 7.0 / 2652 | 248,350 / 27.3 / 2656 |
| Family | Filter | Two requests | 19,348 / 3.7 / 2664 | 75,113 / 7.8 / 2652 | 248,577 / 20.4 / 2656 |
| Family | Labels | Separate | 20,978 / 3.2 / 2664 | 74,174 / 7.3 / 2652 | 237,294 / 24.8 / 2668 |
| Family | Labels | Shared | 19,617 / 3.4 / 2660 | 71,886 / 7.6 / 2652 | 233,122 / 17.3 / 2668 |
| Family | Labels | Two requests | 19,678 / 2.5 / 2664 | 72,035 / 7.0 / 2652 | 233,342 / 19.2 / 2656 |
| Family | Diagram | Separate | 47,947 / 4.9 / 2664 | 155,070 / 9.1 / 2652 | 416,279 / 46.1 / 2656 |
| Family | Diagram | Shared | 37,636 / 2.9 / 2668 | 119,462 / 14.6 / 2656 | 327,142 / 16.3 / 2656 |
| Family | Diagram | Two requests | 33,169 / 3.1 / 2664 | 112,477 / 8.2 / 2652 | 322,812 / 27.2 / 2656 |
| Exclusions | None | Separate | 12,490 / 9.6 / 2656 | 53,984 / 8.9 / 2664 | 210,771 / 27.5 / 2652 |
| Exclusions | L | Separate | 11,526 / 7.6 / 2668 | 46,343 / 11.6 / 2664 | 186,458 / 21.4 / 2652 |
| Exclusions | I | Separate | 12,870 / 5.3 / 2656 | 53,223 / 11.2 / 2664 | 218,853 / 24.6 / 2652 |
| Exclusions | IL | Separate | 11,845 / 5.6 / 2656 | 46,901 / 7.8 / 2664 | 194,426 / 16.6 / 2652 |
| Exclusions | C | Separate | 11,511 / 5.2 / 2648 | 48,146 / 8.7 / 2664 | 187,453 / 16.3 / 2652 |
| Exclusions | CL | Separate | 11,019 / 6.5 / 2656 | 43,673 / 8.5 / 2664 | 174,260 / 24.1 / 2652 |
| Exclusions | CI | Separate | 11,699 / 6.4 / 2656 | 47,906 / 12.7 / 2664 | 191,515 / 20.2 / 2664 |
| Exclusions | CIL | Separate | 11,176 / 6.2 / 2656 | 44,042 / 10.9 / 2664 | 178,292 / 18.4 / 2652 |
| Certainty | Replay | Separate | 168,828 / 26.2 / 2652 | 467,999 / 48.2 / 2656 | 1,154,284 / 76.8 / 2676 |
| Certainty | Replay | Shared | 65,684 / 8.9 / 2652 | 149,493 / 20.5 / 2656 | 271,599 / 32.6 / 2672 |
| Certainty | Standpoint | Separate | 212,773 / 22.6 / 2656 | 545,180 / 39.2 / 2664 | 1,154,108 / 93.2 / 2672 |
| Certainty | Standpoint | Shared | 71,223 / 18.2 / 2652 | 159,140 / 27.4 / 2656 | 272,123 / 42.4 / 2664 |
| Certainty | Diagram | Separate | 503,211 / 46.0 / 2664 | 1,268,941 / 118.3 / 2684 | 2,416,645 / 212.6 / 2684 |
| Certainty | Diagram | Shared | 107,552 / 22.9 / 2664 | 249,199 / 31.4 / 2676 | 429,354 / 38.4 / 2680 |
| Inspection | Scan | Separate | 11,759 / 11.5 / 2660 | 99,690 / 24.8 / 2656 | 292,492 / 50.3 / 2656 |
| Inspection | Scan | Shared | 11,654 / 10.5 / 2648 | 97,180 / 17.5 / 2656 | 284,121 / 45.3 / 2656 |
| Inspection | Overlap | Separate | 11,596 / 12.5 / 2648 | 94,726 / 17.0 / 2656 | 176,630 / 34.5 / 2652 |
| Inspection | Overlap | Shared | 11,616 / 14.0 / 2644 | 93,525 / 23.2 / 2656 | 175,387 / 27.1 / 2648 |
| Inspection | Bound | Separate | 10,608 / 9.6 / 2656 | 67,732 / 25.2 / 2656 | 140,554 / 20.9 / 2656 |
| Inspection | Bound | Shared | 10,665 / 14.5 / 2648 | 67,585 / 22.5 / 2656 | 140,760 / 30.8 / 2656 |
| Inspection | Split | Separate | 12,972 / 11.5 / 2648 | 119,947 / 20.5 / 2656 | 331,986 / 47.0 / 2652 |
| Inspection | Split | Shared | 12,822 / 3.3 / 2648 | 114,298 / 26.7 / 2656 | 317,831 / 35.4 / 2652 |
