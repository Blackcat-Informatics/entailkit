<!-- SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc. -->
<!-- SPDX-License-Identifier: CC-BY-4.0 -->

# EntailKit entailment regimes

This crate is one layer of [EntailKit](https://github.com/Blackcat-Informatics/entailkit#readme),
a Rust logic engine in early development. Use it through
`Engine::materialize` of the [`entailkit`](https://crates.io/crates/entailkit)
library, which checks each closure before it returns one.

It states an RDF 1.2 graph, the axioms and the rules of a regime as one
typed theory over a relation of three operands and reads the triples and
their counts from a closure or a chase that the checker accepted. It
proposes a closure through the EntailKit Datalog evaluator. A theory with a
rule that creates a blank node is chased by the library. The reading of a
graph and the output reserve their steps and their memory on the meter of the
caller before they copy a name or a label. A profile names the
regime and the rules that run:

- `Simple` has no rule. The closure of a graph is the graph.
- `Rdf` has the RDF axioms and the rules `rdfD1`, `rdfD1a` and `rdfD2`.
- `Rdfs` has the RDF and RDFS axioms, the rules of `Rdf` and the rules
  `rdfs1` to `rdfs14a`.
- `RdfsSix` has exactly the rules `rdfs2`, `rdfs3`, `rdfs5`, `rdfs7`,
  `rdfs9` and `rdfs11` and no axiom.
- `D` covers the five datatype rules of OWL 2 Profiles, Table 8, on
  direct literal objects. It types the 32 supported datatype names on
  every graph. Literals keep their original spellings. Membership and
  one equality edge per admitted term remain in the checked closure.
- `OwlRl` runs the 78 rules of OWL 2 Profiles, section 4.3, with
  `rdfs6`, `rdfs8` and `rdfs10`. It checks a finite closure over
  nonempty RDF lists and the admitted datatype map. A checked false
  head returns a certificate, a rule and its matched terms. The result
  has no RDF output. A run without a clash gives no general consistency
  verdict. `OwlRlDomain` leaves new reflexive equalities and new
  triples entirely in the RDF, RDFS, OWL and XML Schema namespaces
  out of the output. Both selections preserve explicit graph triples
  in every delivered closure.

Four rules create blank nodes:

- `rdfD1` creates one node for each literal of a recognized datatype that
  appears in the graph, and `rdfs14` one for each triple term that does. The
  node has the datatype or `rdfs:Proposition` as its type. Each triple with
  the term as its object also holds with the node in its place.
- `rdfD1a` creates one node of each recognized datatype and `rdfs14a` one
  that is a proposition, whether or not the graph has a member of the class.
- The label of a node is a function of the rule, of the terms the node was
  created for and of the labels of the graph. It differs from every label of
  the graph, those inside a triple term included. The output owns it.

The limits of a closure are part of its contract:

- The rule patterns of RDF 1.2 Semantics are informative. One node for each
  literal, and not for each of its triples, is the choice of this crate. The
  results for each triple follow from it by simple entailment.
- A literal of a datatype that is not recognized has no node. The recognized
  datatypes are `rdf:langString`, `rdf:dirLangString` and `xsd:string`.
- A label is scoped to one output. A materialization of an output creates
  further nodes that are equivalent to those it holds.
- The axioms of an `rdf:_n` are asserted for each `rdf:_n` the graph names
  and for no other. What follows only from the others is left out, and it
  can be a triple that names no `rdf:_n`.
- A conclusion whose subject is a literal or a triple term, or whose
  predicate is no identifier, is no RDF 1.2 triple. It is withheld from the
  output and counted.
- A triple term states no triple. `rdfD2` types its predicate as a property
  and `rdfs4` its three terms as resources, at every depth. Only the rules
  that put a node inside it also read those terms.
- Simple, RDF, RDFS and D compute their rule closures even on an
  inconsistent graph. OWL RL refuses a closure on a checked clash.
- OWL Direct is outside these profiles.

`RifRules` takes the rules of a caller in place of a profile. A rule is a
conjunction of frames that concludes a conjunction of frames, and a frame
`object[attribute -> value]` is a triple. A place of a frame holds a
variable, an identifier or a literal:

- A constant that is a blank node or a triple term is refused, and so is a
  variable of a head that no frame of the body binds. Each fault names its
  place.
- Constants are compared as RDF terms. Two literals of one value and of
  different lexical forms are two constants.
- Positional atoms, lists, built-ins, membership, equality, disjunction
  and existential conditions of RIF Core have no form here. The crate reads
  no RIF document.

A term inside a triple term appears in the graph, at every depth, so it has
a node too. Each triple with a triple term as its object also holds with a
triple term that has the node in place of the term inside it. From
`a b <<( c d <<( e f g )>> )>>` the RDFS closure has `a b <<( c d _:n )>>`
and the type `rdfs:Proposition` of `_:n`. The output states such a term as
`Term::Built`, which is equal to the triple term of the same content. A term
of the graph has one node wherever it appears, and a triple term that a rule
built has none of its own.

The fragment that a report names states each of these bounds that applies to
its profile, and its tally counts the conclusions withheld.

The crate is `no_std` and compiles for `wasm32-unknown-unknown`. Beside
the EntailKit workspace it takes only first-party foundation packages of
`thin-rust`, from crates.io. Its public errors report their codes and
fields through `StructuredError`.

Read the [entailment regimes](https://github.com/Blackcat-Informatics/entailkit/blob/main/architecture/calculi/datalog-and-chase.md#entailment-regimes)
in the architecture book for the design.

## License

Code uses `MIT OR Apache-2.0 OR MulanPSL-2.0`. This document uses
`CC-BY-4.0`. See the [licensing guide](https://github.com/Blackcat-Informatics/entailkit/blob/main/LICENSING.md).

The tables of entailment patterns and axiomatic triples follow RDF 1.2
Semantics, © 2004-2026 World Wide Web Consortium, under the W3C Software
and Document License, 2023 version. The D and OWL RL rules follow OWL 2 Profiles,
© 2012 W3C® (MIT, ERCIM, Keio), All Rights Reserved. The package ships
the license text as `LICENSE-W3C`.
