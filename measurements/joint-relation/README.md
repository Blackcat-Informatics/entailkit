<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# A complete family of inspection witnesses

This worked case qualifies the evidence boundary for
[explanations and preimages](../../architecture/research/experiments.md#four-operations-on-the-same-cases).
It makes no performance claim and uses no evaluation family. A separate
SQLite inverse query proposes complete tuples. A portable Rust checker
validates each tuple by forward evaluation and checks the entire finite
domain for omissions. An outside solver can submit witnesses only in
[release certification](../../architecture/qualification/release-certification.md).

## Domain of the check

Use the inspection family of the registered synthetic histories. Supply
the original `histories.json` to the host. Its required SHA-256 is
`95d9395fca4251bdbdce77200e0fd25c23301dcf67d62cf138b2fbcf3baf8865`.
Keep world cargo, clerk, buyer, fact time 10, message time 14 and the
message-only path fixed. The later review cannot affect a source.
The selected projection is the positive report that the shipment passed.
The two readings and five optional authorizations below are additional
choices in this constructed domain.

| Mechanism | File | Source evidence |
| --- | --- | --- |
| 0, report | 0, pass | Original pass |
| 1, selection | 1, disputed | Original pass and failure |
| 2, repetition | 2, copy | Bulletin linked to the pass |
| 3, oversight | 1, disputed | Original pass and failure |

The source signs describe the file. Oversight uses only the pass even
though the file also holds opposition. That opposition remains explicit
under both policies. The support policy admits a pre-existing conflict.
The clear policy requires no opposition in the file. Neither policy
infers anything about an unrelated proposition from the conflict.
Reading zero accepts an attributed copy. Reading one requires an original
or a verification of the copy. A pointer alone supplies no verification.

| Bit | Abducible | Price |
| ---: | --- | ---: |
| 1 | Standing permission | 2 |
| 2 | Special request | 1 |
| 4 | Countersignature | 1 |
| 8 | Manual permission | 3 |
| 16 | Verification of the copy | 1 |

An explanation must derive permission from standing permission, manual
permission or a countersigned special request. It must also supply a pass
under the selected reading and meet the observation policy. A hypothesis
alone supplies no pass. Integrity forbids standing and manual permission
together. This exclusion survives every extension. An unsigned request
also fails integrity, but adding a countersignature repairs it. The
checker tests the upward closure of each proposed exclusion over all
extensions. A failed integrity test alone cannot justify pruning.

For each mechanism and file, report every hypothesis set that works
under some reading and every set that works under both. Quantify the
same set across both readings. Within each answer report all
subset-minimal sets and all sets of minimum summed price. For the
original pass the minimal masks are 1, 6 and 8. Masks 1 and 6 tie at
price two. The copy needs bit 16 as well to pass both readings.
A complete source preimage consists of the files with at least one
witness. Updating one prior source cannot prove coverage. Both report
and the copy file occur as projections. No tuple combines them.

The integrity rule follows the distinction between a failed candidate
and a [forbidden environment](https://dekleer.org/Publications/An%20Assumption-Based%20TMS.pdf).
The two independent signs allow a disputed source under the support
policy. This finite Horn fragment uses subset minimality. It does not
identify that order with entailment or theory minimality in
[paraconsistent abduction](https://arxiv.org/abs/2408.07287).

## Evidence and controls

The caller selects `support` or `clear` separately. A certificate begins
with `JR01` for this exact domain and a byte of zero or one respectively.
Each witness is six bytes in order of mechanism, file, hypothesis mask,
reading, source signs and price. One denotes support and two denotes
opposition in the signs byte. All 768 assignments are in the coverage
domain before applying integrity and the forward relation. The checker
rejects foreign fields, duplicate tuples, incorrect signs and prices,
incomplete records and missing witnesses. Only then can it classify
the family. Each output line gives the mechanism, file, quantifier and
three decimal bit sets for all, minimal and cheapest answers. Bit h of
each set names the hypothesis mask h.

Run these internal checks from this directory. Set `HISTORIES` to the
pinned file. Use Python 3.13.5 with SQLite 3.49.1 and the repository
toolchain. The Rust package is outside the shipping graph and has no
dependencies. The checks use an in-memory database and no outside solver.

```sh
cargo build --release --locked
python3 -B qualify.py "$HISTORIES"
```

Expect 105 supported and 49 clear witnesses. Both policies give 24
classifications including empty answers. The 12 damaged inputs include
a missing tied explanation, a missing second reading, an invented
pair, duplicate and malformed evidence, an unknown hypothesis, both
integrity failures, a copy without verification, changed signs, a wrong
price and a different policy. Require a typed failure and no answers.

## Separate release qualification

Use the same frozen checker and histories after the internal checks.
The [solver encoding](certification/inspection.lp) SHA-256
`8d221a631d1506b00834c5f684a54a498b36b895c002bdec670b49f09c5fbc1f`
spells out the finite choice and compatibility rules. Each stable model
must project to exactly one witness. Opposition is its own atom. An
absent adverse record counts as absence only on the complete file
inventory. There is no translation of arbitrary theories, unbounded
vocabularies or integrity constraints outside this fragment.

Use a separate CPython 3.13 environment on Linux x86-64. The following
wheel digests identify the local certification inputs.

| Project | Terms | Wheel SHA-256 |
| --- | --- | --- |
| [clingo 5.8.3](https://pypi.org/project/clingo/5.8.3/) | MIT | `f1a9073838dca752ad23a3ff3bc53a1ecf5bf0db946183420afc6cf3ee793922` |
| [cffi 2.1.1](https://pypi.org/project/cffi/2.1.1/) | MIT-0 | `a931079504ecc49efed7744c476a5c343a92fabf66dec2db95edb1b2fdc770e2` |
| [pycparser 3.12](https://pypi.org/project/pycparser/3.12/) | BSD-3-Clause | `a076f3f489b39b43ed13563a1dafe42447445bec2e294154ec5c57fcdda4c85e` |

Set `QUALIFICATION_PYTHON` to the isolated interpreter. Only the
certification command invokes it. Permit one worker and 15 seconds per
solver process. Use the default preprocessing with `--outf=2 --models=0
--parallel-mode=1 --seed=0` and `-c clear=0` or `-c clear=1` on standard
input. First require the two singleton models of a choice of exactly
one of two atoms. Require complete enumeration, an exact match to the
relational inverse and independent verification of every proposed set.
The solver verdict alone proves no membership or absence.

```sh
python3 -B certify.py "$QUALIFICATION_PYTHON" "$HISTORIES"
```
