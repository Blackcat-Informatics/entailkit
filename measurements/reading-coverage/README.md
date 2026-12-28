<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# Which readings does a proof cover?

At full coverage, sharing a checked family across eight questions takes
13.0% to 17.4% of the retired instructions of checking the family eight
times. The comparison holds for the three encodings and both policies in
this [registered case](case.json)
SHA-256 `9f13360a4d9d60a151fdf38309951effaff8a1c69a74b05d69d553b9f0e5be12`.
The case uses one synthetic source for tuning. It gives no estimate for
other sources. Keep per-member replay as the reference. It needs the
fewest instructions and the fewest proof bytes on these families.

## What one answer means

Use the [inspection domain](../joint-relation/README.md#domain-of-the-check)
with its mechanisms, files, permissions, two readings and 16 shapes.
The original [history](../deception/histories.json)
has SHA-256 `95d9395fca4251bdbdce77200e0fd25c23301dcf67d62cf138b2fbcf3baf8865`.
The support policy admits a disputed pass when the shape permits that
file. The clear policy excludes the file. The strict reading requires an
original or verification of a copy. The other reading accepts an
attributed copy. A single witness binds all these choices.

For each policy, eight shapes ask about all admissible witnesses. The
other eight ask about that family and four more. Conditions 1, 2 and 4
require standing permission, a special request and a countersignature
respectively. Condition 3 takes the union of conditions 1 and 2, counting
a common member once. It requires coverage of both. There are 48 families
and 384 requested answers per policy.

The questions occur in this order.

1. Is the reading strict in every member?
2. Is it non-strict in every member?
3. Is strict or its negation true in every member?
4. Is strict and its negation false in every member?
5. Does every file support a pass?
6. Does every file oppose a pass?
7. Does every file support a pass without opposition?
8. Does every file oppose a pass without support?

The first four questions use [classical precisifications](../../architecture/calculi/nonclassical.md).
Evaluate the entire formula in each member before quantifying. If
both readings occur, neither the atom nor its negation is super-true.
The disjunction is still super-true and the conjunction super-false.
The last four use two independent signs. A pass in one file and a pass
with opposition in another give universal support. Opposition occurs
somewhere. Neither universal opposition nor uncontested universal
support follows.

## Evidence

The producer extends each mechanism by a permitted mask and a reading.
The checker starts from each ten-bit assignment. Its number is
`256 * mechanism + 64 * file + 2 * mask + strict`. Of 1,024 positions,
256 encode a nonexistent fourth file. They too must be absent. In a full
claim the checker tests both inclusion directions, a witness of
nonemptiness and every local value. The five local columns are support,
opposition, strict, excluded middle and contradiction. A sixth column
at bit zero records membership. The columns are zero outside the family.

- **Replay** lists each member and its six bits in ascending order.
- **Standpoint** represents the family as a finite set of precisifications
  and five extensions for a single rigid subject. Each sign is a separate
  concept. This matches the ground fragment of
  [Standpoint EL](https://www.ijcai.org/proceedings/2023/0363.pdf).
- **Diagram** compiles the six columns to ordered Boolean decisions.
  The checker validates backward edges and bit order, then establishes
  equivalence by evaluating every assignment. This is a finite check of
  the equivalence obligation in
  [certified knowledge compilation](https://arxiv.org/abs/2501.12906).
  It uses no external solver or general proof format.

A proof records the edition, cargo, message time, path, policy, shape,
condition and method in eight bytes followed by a two-byte witness.
The first four bytes are 1, 1, 14 and 0. Policies use 0 for support
and 1 for clear. Methods use 0 for replay, 1 for standpoint and 2 for
diagram. The first member witnesses a nonempty family. An empty
inventory uses 65535 in the witness field.
Integers use little-endian order. Replay records take a two-byte number
and one byte of flags. Standpoint writes six bit sets of 128 bytes each.
Diagram writes six two-byte roots, then nodes with a one-byte bit and two
two-byte children. Zero and one are terminals. Nodes start at two.
A child must already exist and test a lower bit. A self-reference
cannot ground a claim. The oracle reconstructs columns as integers and
compares them with an independent enumeration from the source.

For an individual proof use `reading-coverage full support 15 3 replay`
with the proof on standard input. The eight two-byte answers name the
first refuting member or give a status. A missing counterexample licenses
65535 only on a complete nonempty family. A page gives 65534, a checked
empty family gives 65533, a source assertion gives 65532 and a truncated
page gives 65531. Replace `full` with `page`, `assertion` or `truncated`
to check the members supplied without assuming completeness. A checked
countermodel works even on one page. Support, opposition, conditional
membership, a countermodel and the coverage claim can each be inspected
separately. The controls corrupt membership, scope, a sign, the witness
and an edge. They also submit only one side of a union.

## Budget and results

The grant covers a whole shape. Reserve one status step first. Charge
setup, search, logging, checking and delivery as specified in the case.
Separate mode rebuilds and checks a proof per answer. Shared mode keeps
that proof only for the eight questions on the same family. Both deliver
each answer as soon as it fits, with the proof on first use. An abandoned
proof still costs work. Across the grid 863 of the 2,496 invocations
stop short of full delivery. All retained answers pass verification.

The first six four-byte words of a batch give the five charges and the
unused grant. Subtract one from the delivery charge to count the answers.
Each group begins with a two-byte proof length and the proof. One answer
follows in separate mode and up to eight follow in shared mode. A stop
can leave a shorter final group. Evidence in each retained record is the
base64 encoding of that batch. To inspect one retained proof and its
eight judgments, choose a full shared batch and read its first group.

```sh
python3 -B - <<'PY'
import base64, json, lzma, struct
with lzma.open("results.jsonl.xz", "rt") as source:
    batch = next(row for row in map(json.loads, source)
                 if row["key"] == ["support", 0, "replay", "shared", 4194304, 0])
packet = base64.b64decode(batch["evidence"], validate=True)
end = 26 + int.from_bytes(packet[24:26], "little")
print("binding and witness", struct.unpack_from("<8BH", packet, 26))
print("members and flags", list(struct.iter_unpack("<HB", packet[36:end])))
print("answers", struct.unpack_from("<8H", packet, end))
PY
```

The table gives checked answers out of 384 at each grant in steps.

| Policy, method, mode | 4096 | 8192 | 16384 | 32768 | 65536 | 131072 | 262144 | 524288 | 1048576 | 2097152 | 4194304 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| support replay separate | 16 | 42 | 84 | 154 | 248 | 384 | 384 | 384 | 384 | 384 | 384 |
| support replay shared | 48 | 132 | 219 | 384 | 384 | 384 | 384 | 384 | 384 | 384 | 384 |
| support standpoint separate | 0 | 0 | 16 | 48 | 104 | 174 | 287 | 384 | 384 | 384 | 384 |
| support standpoint shared | 0 | 0 | 128 | 192 | 384 | 384 | 384 | 384 | 384 | 384 | 384 |
| support diagram separate | 0 | 0 | 0 | 12 | 28 | 64 | 130 | 205 | 348 | 384 | 384 |
| support diagram shared | 0 | 0 | 0 | 84 | 168 | 296 | 384 | 384 | 384 | 384 | 384 |
| clear replay separate | 16 | 44 | 88 | 156 | 250 | 384 | 384 | 384 | 384 | 384 | 384 |
| clear replay shared | 48 | 128 | 216 | 384 | 384 | 384 | 384 | 384 | 384 | 384 | 384 |
| clear standpoint separate | 0 | 0 | 16 | 48 | 104 | 176 | 288 | 384 | 384 | 384 | 384 |
| clear standpoint shared | 0 | 0 | 128 | 192 | 384 | 384 | 384 | 384 | 384 | 384 | 384 |
| clear diagram separate | 0 | 0 | 0 | 16 | 32 | 72 | 140 | 220 | 376 | 384 | 384 |
| clear diagram shared | 0 | 0 | 0 | 128 | 192 | 320 | 384 | 384 | 384 | 384 | 384 |

At the largest grant all methods agree. The remaining answers after the
yes count each have a checked countermodel. Bytes cover proofs alone.
Checks include decoding charges, the domain, diagram edges and positions
examined to answer the questions. Instructions and milliseconds sum the
per-shape medians per batch. Instructions subtract the zero-batch
invocation. Time covers the measured code including delivery. Peak gives
the largest resident high water mark in bytes among the full runs.

| Policy, method, mode | Yes | Proof bytes | Check steps | Instructions | ms | Peak |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| support replay separate | 168 | 36576 | 611364 | 44459623 | 4.332 | 2740224 |
| support replay shared | 168 | 4572 | 235296 | 7540108 | 0.908 | 2727936 |
| support standpoint separate | 168 | 298752 | 873540 | 71249018 | 6.462 | 2805760 |
| support standpoint shared | 168 | 37344 | 268068 | 10894475 | 1.154 | 2740224 |
| support diagram separate | 168 | 84088 | 6454284 | 399472334 | 36.170 | 2772992 |
| support diagram shared | 168 | 10511 | 965661 | 51925590 | 4.849 | 2736128 |
| clear replay separate | 192 | 25776 | 617312 | 44105656 | 4.533 | 2723840 |
| clear replay shared | 192 | 3222 | 250694 | 7661784 | 0.889 | 2711552 |
| clear standpoint separate | 192 | 298752 | 890288 | 71078066 | 6.630 | 2805760 |
| clear standpoint shared | 192 | 37344 | 284816 | 11039328 | 1.230 | 2740224 |
| clear diagram separate | 192 | 73488 | 5298336 | 372123534 | 30.958 | 2748416 |
| clear diagram shared | 192 | 9186 | 835822 | 48672194 | 4.501 | 2723840 |

Each ratio divides shared cost by separate cost. The registered
prediction requires a ratio at most 0.90 for instructions in every row.

| Policy | Method | Instructions | Time |
| --- | --- | ---: | ---: |
| support | replay | 0.1696 | 0.2097 |
| support | standpoint | 0.1529 | 0.1785 |
| support | diagram | 0.1300 | 0.1340 |
| clear | replay | 0.1737 | 0.1961 |
| clear | standpoint | 0.1553 | 0.1856 |
| clear | diagram | 0.1308 | 0.1454 |

## Reproduction

Run from this directory. Use the [retained batches](results.jsonl.xz)
SHA-256 `ab11503c71104c566ff85fb57fa6e2b96fd8aa8fc5f063d7e4a1d494c99a5a06`
to verify the observations without timing a new series.

```sh
set -eu
python3 -B ../../tools/score.py check case.json
python3 -B study.py report ../joint-relation ../deception/histories.json results.jsonl.xz
RUSTFLAGS="-D warnings" cargo build --release --locked
RUSTFLAGS="-D warnings" cargo test --release --locked
python3 -B oracle.py ../joint-relation ../deception/histories.json
```

For a new series the registration pins the source files, binary and
host. The runner requires Linux counters for user instructions and
cycles at full coverage on CPU 7 with the performance governor. Each
process has 512 MiB of address space and a 15 second time limit.
A smaller grant runs two matching batches. At the cap each of three
repetitions pairs a zero-batch invocation with eight matching batches.
The runner shuffles the jobs with seed 9513. It creates a fresh file
and rejects an existing path.

```sh
set -eu
python3 -B study.py measure ../joint-relation ../deception/histories.json fresh.jsonl
xz -k fresh.jsonl
python3 -B study.py report ../joint-relation ../deception/histories.json fresh.jsonl.xz
```
