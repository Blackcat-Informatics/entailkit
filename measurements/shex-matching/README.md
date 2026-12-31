<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# ShEx verdicts beside PurRDF, and the cost of preparation and matching

What do the preparation of a ShEx schema and the validation of a graph cost as
one part of the input grows? And does the validator of `entailkit-shex` give the
verdicts that shexTest states and that PurRDF gives? The package measures the
first with input that it builds itself. The second needs the crates of PurRDF,
which no package here takes, so [its program](qualification/main.rs) builds
outside the repository.

## The comparison

The corpus is [shexTest](https://github.com/shexSpec/shexTest/tree/v2.1.0) 2.1.0,
under the MIT License. The other validator is `purrdf-shex` 5.1.5, which also
reads the ShExC, ShExJ and Turtle and supplies the regular expressions. Each validation entry gives a schema, a graph and one or
more pairs of a node and a shape. Both validators read the same syntax tree and
the same triples. An entry counts only when both give the stated result for each
pair. Every other outcome prints with its name, a refusal included. Each schema
of `negativeStructure` has to be refused for its structure.

| Entries | Pairs | Both as stated | Other | Structure tests | Refused as stated |
|---:|---:|---:|---:|---:|---:|
| 1,105 | 1,110 | 1,105 | 0 | 14 | 14 |

PurRDF's syntax tree keeps a numeric bound as an integer or a double. The
conversion writes the shortest decimal form of it, so this comparison says
nothing about bounds of more digits. The tests of the package cover those.

The corpus does not separate the two validators on incoming triples. PurRDF
fails a node when an incoming triple with a named predicate matches no
constraint or exceeds a count. The specification lets such a triple stay
unmatched, and `entailkit-shex` follows it.

## The families

Each family grows in one respect. The program for PurRDF states the same families
in ShExC and Turtle and checks that both validators agree on each.

| Family | What grows |
|---|---|
| inclusions | The levels of a triple expression, each of which includes the one below twice. The slots double at each level |
| choices | The constraints on one predicate and the triples with it. Each constraint admits the values from its own place on |
| incoming | The triples that enter one node, under one inverse constraint |
| chain | The nodes of a path, each of which has to have the shape of the first |
| dense | The nodes of a graph in which each leads to every one, under the same recursive shape |
| records | The nodes with six triples each, all checked against one shape without recursion |

Preparation depends on the schema alone, so a family with one schema has one row.
A step is one unit charged to the account. An occurrence is one use of a triple
expression in a shape, and a slot is one use of a constraint.

| Family | Size | Steps | Occurrences | Slots | Allocations | Peak bytes | Plan bytes |
|---|---:|---:|---:|---:|---:|---:|---:|
| inclusions | 4 | 342 | 95 | 32 | 79 | 4,625 | 3,569 |
| inclusions | 8 | 3,326 | 1,535 | 512 | 107 | 57,073 | 55,409 |
| inclusions | 12 | 49,510 | 24,575 | 8,192 | 137 | 887,249 | 884,849 |
| choices | 4 | 106 | 5 | 4 | 46 | 1,105 | 785 |
| choices | 8 | 212 | 9 | 8 | 60 | 2,017 | 1,409 |
| choices | 16 | 472 | 17 | 16 | 82 | 3,841 | 2,657 |
| incoming | any | 35 | 2 | 1 | 38 | 485 | 317 |
| chain | any | 35 | 2 | 1 | 41 | 656 | 341 |
| dense | any | 35 | 2 | 1 | 41 | 656 | 341 |
| records | any | 129 | 9 | 5 | 59 | 1,365 | 821 |

A validation uses the retained plan. The states are the fewest with which a
request admits the case, over the searches at every node. The charged peak is the
most memory that the account held, and the peak bytes are what the allocator saw.
The time is the mean of 16 calls, in microseconds. PurRDF prepares the schema
inside each call, which its figures include. The times of `entailkit-shex` come from
a build that executes 4% fewer instructions over all the families than the
present one.

| Family | Size | States | Steps | Allocations | Charged peak | Peak bytes | Report bytes | Time | PurRDF allocations | PurRDF peak | PurRDF time |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| inclusions | 4 | 5 | 750 | 17 | 4,312 | 4,004 | 88 | 8.4 | 175 | 42,344 | 30.4 |
| inclusions | 8 | 5 | 11,790 | 21 | 54,232 | 53,924 | 88 | 40.4 | 1,725 | 645,016 | 406.7 |
| inclusions | 12 | 5 | 188,430 | 25 | 852,952 | 852,644 | 88 | 837.3 | 24,923 | 10,261,624 | 9,928.6 |
| choices | 4 | 10 | 190 | 18 | 3,104 | 2,672 | 1,176 | 3.2 | 54 | 3,024 | 4.3 |
| choices | 8 | 36 | 936 | 24 | 8,096 | 6,464 | 4,440 | 10.3 | 162 | 6,712 | 22.0 |
| choices | 16 | 136 | 5,644 | 30 | 27,872 | 20,960 | 17,496 | 41.6 | 572 | 19,528 | 85.2 |
| incoming | 100 | 0 | 813 | 29 | 8,256 | 6,808 | 88 | 13.4 | 132 | 12,736 | 15.5 |
| incoming | 1,000 | 0 | 8,013 | 38 | 62,144 | 49,896 | 88 | 156.9 | 1,038 | 113,520 | 84.5 |
| incoming | 10,000 | 0 | 80,013 | 50 | 780,224 | 659,976 | 88 | 885.3 | 10,046 | 1,146,960 | 1,192.5 |
| chain | 100 | 0 | 1,610 | 934 | 48,352 | 41,372 | 88 | 62.5 | 825 | 18,752 | 94.2 |
| chain | 1,000 | 0 | 16,010 | 9,190 | 397,792 | 356,956 | 88 | 630.2 | 8,033 | 180,032 | 934.1 |
| chain | 10,000 | 0 | 160,010 | 91,698 | 6,095,584 | 4,844,380 | 88 | 7,675.8 | not run | not run | not run |
| dense | 4 | 0 | 165 | 43 | 2,728 | 2,136 | 88 | 4.8 | 218 | 3,128 | 24.7 |
| dense | 8 | 0 | 585 | 106 | 5,672 | 4,520 | 88 | 11.1 | 287,447 | 7,752 | 37,577.5 |
| dense | 64 | 0 | 33,345 | 1,372 | 132,008 | 126,424 | 88 | 673.6 | not run | not run | not run |
| records | 100 | 0 | 6,900 | 1,220 | 21,096 | 16,668 | 8,800 | 218.9 | 2,028 | 26,202 | 261.3 |
| records | 1,000 | 0 | 69,000 | 12,170 | 193,896 | 153,084 | 88,000 | 1,853.3 | 20,035 | 254,650 | 2,273.6 |
| records | 10,000 | 0 | 690,000 | 121,669 | 1,921,896 | 1,517,260 | 880,000 | 25,202.5 | 200,042 | 2,911,164 | 31,664.1 |

## What the figures show

- **The account covers the allocator.** The charged peak is at or above the peak
  of the allocator in every case, so a ceiling on memory holds.
- **Preparation grows with the slots that a shape has**, and is paid once. At 12
  levels a retained plan saves most of the time that PurRDF spends in each call.
- **A search enters few states.** For *n* constraints with nested choices it
  enters n(n + 1)/2. Incoming triples enter none.
- **Recursion stays polynomial and off the stack.** On eight nodes that all lead
  to each other PurRDF takes tens of milliseconds, because it drops a result that rests on
  an assumption and derives it again on each path. It is not run on 64 nodes. On
  the chain of 10,000 nodes it overflows the main thread's stack of 8 MiB, so the
  row has no figures.
- **Plain records show no lead in time.** Two runs of the largest case put
  PurRDF ahead once and `entailkit-shex` once, by about a quarter. The host is
  shared, so a difference of that size means nothing here. The allocations and
  the peak are lower at every size.

The table gives one observation of each case on one host. The times show how each
family grows and rank nothing else. The counts and the bytes are the same on each run.

The host runs Linux 7.3.8-1-cachyos on an AMD Ryzen AI Max+ 395. The compiler is
rustc 1.103.0-nightly (47a8f579a 2026-12-20), with the lockfile of this directory.

## Reproduction

From this directory, the measurement of `entailkit-shex` is:

```sh
cargo run --release --locked
```

The columns are the family, the size, whether every node conforms, then for
preparation the steps, occurrences, slots, allocations, peak bytes and retained
bytes, and then for the validation the states, steps, allocations, charged peak,
peak bytes, retained bytes and nanoseconds.

For PurRDF, set `CHECKOUT` to the root of this repository and `CORPUS` to a
checkout of shexTest at the tag, or to `vectors/shexTest` in PurRDF, which holds
the same files. The crates of PurRDF use the MIT, Apache 2.0 or MulanPSL 2.0
license. Work in an empty directory outside the repository.

```sh
set -eu
cat > Cargo.toml <<END
[package]
name = "shex-qualification"
version = "0.0.0"
edition = "2024"
[workspace]
[[bin]]
name = "shex-qualification"
path = "$CHECKOUT/measurements/shex-matching/qualification/main.rs"
[dependencies]
entailkit-core = { path = "$CHECKOUT/crates/entailkit-core" }
entailkit-rdf = { path = "$CHECKOUT/crates/entailkit-rdf" }
entailkit-session = { path = "$CHECKOUT/crates/entailkit-session" }
entailkit-shex = { path = "$CHECKOUT/crates/entailkit-shex" }
purrdf-core = "=5.1.5"
purrdf-lex = "=5.1.5"
purrdf-rdf = "=5.1.5"
purrdf-shex = "=5.1.5"
thin-rust-alloc-probe = "=0.1.3"
END
cargo run --release -- corpus "$CORPUS"
cargo run --release -- cases
```

The columns of `cases` are the family, the size, and the allocations, peak bytes
and nanoseconds of one call.
