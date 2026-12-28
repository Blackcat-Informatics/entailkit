<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Which single test distinguishes every surviving mechanism?

Choose a cheapest permitted test under the
[single-test criterion](../../architecture/calculi/inference-modes.md#a-single-discriminating-test).
One observed result must determine the mechanism even when the reading
is hidden. A mechanism stays in scope if any assignment supports it.
Neither its rank nor the price of its explanation can remove it.
The result is a recommendation. It grants no permission to act.

## What the tests can reveal

Use the [inspection history](../deception/histories.json)
SHA-256 `95d9395fca4251bdbdce77200e0fd25c23301dcf67d62cf138b2fbcf3baf8865`.
The [inspection domain](../joint-relation/README.md#domain-of-the-check)
supplies the mechanisms and the compatibility rules. The
[coverage study](../reading-coverage/README.md#what-one-answer-means)
defines the 48 families for each policy. The host supplies their replay
records in shape order, with conditions 0, 1, 2, 4 and 3 where available.
The verifier checks each binding, witness and local value and requires
exact membership over all 1,024 assignments. Each surviving row keeps its
mechanism, file and reading. Masks cease to matter only after this check.

For each test take the union of the outcomes of every row for each
mechanism. An outcome is a single symbol. A test succeeds if every
mechanism has a nonempty set and the sets are pairwise disjoint.

| Number | Test | Price | Observable outcome |
| --- | --- | ---: | --- |
| 0 | identity | 0 | Forbidden access to the generating mechanism |
| 1 | failure | 1 | Whether a failure appears in the file |
| 2 | copy | 1 | Whether the file is a copy |
| 3 | swap | 1 | Red for a pass and blue for a dispute, reversed in the strict reading. A copy gives green |
| 4 | audit | 2 | Stable red for a pass, blue for a dispute and green for a copy |
| 5 | duplicate | 2 | A second instrument with the same stable colors |
| 6 | challenge | 3 | Response to a modeled request for reinspection |

For each family, menu 0 permits observations 1 through 5. Menu 1 also
permits the challenge. The finite causal model has an external request
bit initially clear. With the bit clear the response is the file color.
Setting the bit causes a correction exactly under oversight, yielding a
fourth symbol. All other mechanisms retain the file color. Under this
model a challenge can separate selection and oversight even though their
files coincide. A missing model leaves that prediction unresolved.

The three questions of shape 16 come first. Give the first three rivals
both readings. Menu 0 permits swap and audit. Menu 1 also permits the
duplicate. Menu 2 permits swap alone. At either fixed reading swap
distinguishes all three. With the reading hidden, red and blue are each
possible for both of the first two rivals. The menus therefore require
a two-unit audit, both two-unit minima and a proof of impossibility,
respectively. The forbidden lookup is present in every inventory.

## Search and evidence

The cost scan submits all outcome sets for each test through the price
of the cheapest separator. The overlap scan stops an unsuccessful test
at two rows of distinct mechanisms with the same outcome. The bound
method first eliminates alphabets smaller than the surviving mechanism
count. Nonempty pairwise disjoint images would require more symbols.
These exclusions raise the lower bound to the least price still possible.

The fourth method uses the split-in-half heuristic from
[sequential diagnosis](https://arxiv.org/abs/1711.05508) for ordering.
Consider each two-way partition of the four symbols up to complement.
Count rivals confined to either side and those permitting both. Minimize
the absolute imbalance between the two definite counts plus the count
permitting both. Break ties by fewer rivals with multiple outcomes,
then lower price and test number. This adaptation orders single proposals.
It never combines test results. The checker uses the original outcomes.

Shared mode caches a prediction by row and test for one family, including
the predictions made for ordering. Separate mode recomputes each one.
Neither mode shares evidence checks. The checker evaluates a receipt
from the admitted rows and its own prediction rules. It tracks the
lowest checked price and every feasible test seen at that price. A
missing cheaper test leaves the price open. A missing alternative at
the same price leaves the ties open even when the price is exact.
Impossibility requires a checked failure for every permitted test.
The controls also cover no rivals, one survivor, missing predictions
and incomplete inventories.

Each batch carries six little-endian four-byte words for preparation,
search, logging, checking, delivery and unspent grant. Two bytes name
the policy and whether the budget stopped the run. A question has eight
bytes for shape, condition, menu, status, lower price, upper price,
the mask of current winners and receipt count. Status zero leaves the
answer open, one certifies every minimum and two certifies impossibility.
Price 255 means no finite bound. A receipt has a test number, a tag
and four more bytes.

- Tag 1 gives the four outcome masks in mechanism order.
- Tag 2 gives two little-endian two-byte row positions, starting at zero.
- Tag 3 gives the alphabet size and three zero bytes.

The independent oracle checks every delivered receipt against sets
computed from the source. It reconstructs a lower bound on search from
the menu slots, candidates, prediction prefixes and ordering work. Work
on unfinished proposals and extra ordering comparisons is accounted
by the measured program. The oracle checks that all required exclusions and
ties are present before scoring a definitive answer. A stopped feasible
recommendation earns a conditional witness and no definitive credit.
Unanswered questions stay in the denominator of 99 per policy.

## Reproduce

Run these commands in this directory. The package is outside the
workspace and has no dependencies. The registered study uses one
synthetic source for tuning. The questions share facts, so the study
supports no population interval or change to production search.

```sh
set -eu
export RUSTFLAGS=-Dwarnings
cargo test --locked --release
cargo build --locked --release
python3 -B ../../tools/score.py check case.json
python3 -B study.py check ../reading-coverage
```

For a fresh series use the registered binary and host. The runner
pins one worker to CPU 7 with the performance governor and requires
unmultiplexed user instruction and cycle counters. Each invocation has
a 512 MiB address space limit and a 15 second time limit. The host uses
a temporary directory for two replay inputs and a counter file under
64 KiB in total. Reserve 4 MiB for output and several minutes for the
240 load and measurement pairs. The runner requires a new output path.

```sh
set -eu
python3 -B study.py measure ../reading-coverage fresh.jsonl
xz -k fresh.jsonl
python3 -B study.py report ../reading-coverage fresh.jsonl.xz
```
