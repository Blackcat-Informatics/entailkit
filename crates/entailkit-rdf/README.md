<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit RDF 1.2 views

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. The
[`entailkit`](https://crates.io/crates/entailkit) library takes its terms
and triples for the operation that materializes a graph. A theory stated
natively needs none of it.

It provides a view of an RDF 1.2 graph and reads that view into the typed
theory the engine prepares. A caller holds the graph as triples over terms
that borrow its text: identifiers, blank nodes, literals and triple terms.
A binding gives the identifiers their meaning in a draft: the relation each
predicate states, the predicate that links a reifier to its triple term,
the predicate that annotates a reifier with a scope, and the scope each
annotation names. The crate holds no vocabulary and no parser.

Reading adds constants and claims to a draft that already declares the
relations, the scopes and the rules:

- A triple whose predicate states a relation is asserted in the scope of
  the graph.
- A triple term asserts nothing by being a term. It is asserted in each
  scope that annotates its reifier, and in no other scope.
- A triple term whose reifier has no scope annotation is recorded as
  quoted, and no answer uses it as a premise.
- A triple that the binding does not cover is reported with its position
  in the graph. A predicate with no binding and a predicate with two
  bindings are both reported.

A theory read from a graph and a native statement of the same declarations
have one snapshot identity. A completed attempt on a question returns the
same result, the same work and the same evidence identities in both. Each
reifier of a triple term states a claim, so two reifiers of one triple
term state that claim twice. A triple or a question at fault adds nothing
to the draft unless the draft is full.

The reading covers relations over individuals that identifiers name. A
blank node, a literal and a triple term are not read as an operand of a
relation, and a graph states no rule.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io. Its public errors report their codes and
fields through `StructuredError`.

Read the [architecture book](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/README.md) for the
intended design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).
