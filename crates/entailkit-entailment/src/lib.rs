// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Materialization of an RDF 1.2 graph under an entailment regime.
//!
//! A [`Profile`] names a regime and the rules that run under it: simple
//! entailment, RDF, RDFS, the six RDFS rules of [`Profile::RdfsSix`] or
//! the datatype rules of [`Profile::D`].
//! [`Program::read`] states a graph, the axioms and the rules of a profile
//! as one typed theory over a relation of three operands. The rules of RDFS
//! quantify over predicates, so a predicate is an operand like the subject
//! and the object. Every term of the graph is one constant, a blank node, a
//! literal and a triple term included.
//!
//! [`Program::derive`] proposes the closure of a profile that creates no
//! node through the Datalog evaluator. A caller chases the theory of a
//! profile that [creates nodes](Profile::creates_nodes).
//! [`Program::results`] and [`Program::chased`] read the triples and a
//! [`Tally`] from a closure or a chase that a checker accepted. The package
//! decides nothing, calls no checker and holds no chase.
//!
//! Four rules create blank nodes. `rdfD1` creates one for each literal of a
//! recognized datatype that is an object of a triple of the graph, and
//! `rdfs14` one for each such triple term. Each triple with the term as its
//! object also holds with the node in its place. `rdfD1a` creates one node
//! of each recognized datatype and `rdfs14a` one proposition, whatever the
//! graph holds. A relation beside that of the triples names what each node
//! is for, so one term has one node and the chase ends. [`Triples`] owns the
//! labels.
//!
//! A closure is bounded in six ways. [`Profile::fragment`] names each bound
//! of the regime that it covers, and [`Withheld`] counts the conclusions
//! left out of the output:
//!
//! - The RDF and RDFS regimes have axioms for every `rdf:_n`. A program
//!   holds those of the `rdf:_n` the graph names. What follows only from
//!   the others is left out, and it can be a triple that names no `rdf:_n`.
//! - A literal or a triple term has one node, and not one for each of its
//!   triples. The patterns of the specification are informative and leave
//!   the number open. The results for each triple follow by simple
//!   entailment.
//! - A term that stands only inside a triple term has no node. A build with
//!   the `construction-exercise` feature has one for it, and builds each
//!   triple term with the node in its place.
//! - The closure is taken over triples with any term in any place. RDF
//!   syntax admits only some of them, and the output holds those alone.
//! - A triple term is one constant and states no triple. `rdfD2` types its
//!   predicate as a property and `rdfs4` its terms as resources. No other
//!   rule of the default build reads the terms inside it.
//! - Only D reads values. It records the membership of each admitted
//!   literal object and one representative of its value. No profile
//!   establishes consistency.
//!
//! Language tags compare without regard to ASCII case. The literals
//! `"x"@en` and `"x"@EN` name one constant and join in rules. The lexical
//! form, datatype and base direction must match exactly.
//!
//! RDF and RDFS recognize `rdf:langString`, `rdf:dirLangString` and
//! `xsd:string`. D uses [`Datatype::ALL`] with each
//! [restriction](Datatype::restriction).

#![no_std]

extern crate alloc;

mod output;
mod program;
mod results;
mod rules;

#[cfg(feature = "construction-exercise")]
pub use entailkit_rdf::Built;
pub use entailkit_rdf::{Direction, Literal, Term, Triple};
pub use entailkit_theories::Datatype;
pub use output::Triples;
pub use program::{Boundary, GraphFault, Program, Unread, same_graph};
pub use results::{Fired, Results, Tally, Withheld};
pub use rules::{Profile, Rule, SPECIFICATION};
