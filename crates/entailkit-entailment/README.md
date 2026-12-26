<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit entailment regimes

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Use it through
`Engine::materialize` of the [`entailkit`](https://crates.io/crates/entailkit)
library, which checks each closure before it returns one.

It states an RDF 1.2 graph, the axioms and the rules of a regime as one
typed theory over a relation of three operands, proposes the closure
through the EntailKit Datalog evaluator and reads the triples and their
counts from a closure that the checker accepted. A profile names the regime
and the rules that run:

- `Simple` has no rule. The closure of a graph is the graph.
- `Rdf` has the RDF axioms and the rule `rdfD2`.
- `Rdfs` has the RDF and RDFS axioms and the rules `rdfD2` and `rdfs1` to
  `rdfs13`.
- `RdfsSix` has exactly the rules `rdfs2`, `rdfs3`, `rdfs5`, `rdfs7`,
  `rdfs9` and `rdfs11` and no axiom.

The limits of a closure are part of its contract:

- The rules `rdfD1`, `rdfD1a`, `rdfs14` and `rdfs14a` conclude about a new
  blank node. No profile runs them.
- The axioms of an `rdf:_n` are asserted for each `rdf:_n` the graph names
  and for no other. What follows only from the others is left out, and it
  can be a triple that names no `rdf:_n`.
- A conclusion whose subject is a literal or a triple term, or whose
  predicate is no identifier, is no RDF 1.2 triple. It is withheld from the
  output and counted.
- A triple term is one constant, and no rule reads the terms inside it. The
  terms of a triple that is only quoted get no type from `rdfD2` or `rdfs4`.
- No rule finds a graph inconsistent. An inconsistent graph entails every
  triple, and its closure is that of the rules.
- The datatype, OWL and RIF regimes are not provided.

The fragment that a report names states each of these bounds that applies to
its profile, and its tally counts the conclusions withheld.

The crate is `no_std`, depends on no package outside the EntailKit
workspace and compiles for `wasm32-unknown-unknown`.

Read the [entailment regimes](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/calculi/datalog-and-chase.md#entailment-regimes)
in the architecture book for the design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).

The tables of entailment patterns and axiomatic triples follow RDF 1.2
Semantics, © 2004-2026 World Wide Web Consortium, under the W3C Software
and Document License, 2023 version. The package ships that text as
`LICENSE-W3C`.
