// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Materialization of an RDF 1.2 graph under an entailment regime or under
//! the rules of a caller.
//!
//! A [`Profile`] names a regime and the rules that run under it: simple
//! entailment, RDF, RDFS, the six RDFS rules of [`Profile::RdfsSix`],
//! the datatype rules of [`Profile::D`] or the OWL RL rules of
//! [`Profile::OwlRl`] and [`Profile::OwlRlDomain`].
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
//! recognized datatype that appears in the graph, and `rdfs14` one for each
//! triple term that does, including a triple term inside another triple term.
//! Each triple with the term as its object also holds with the node in its
//! place. `rdfD1a` creates one node
//! of each recognized datatype and `rdfs14a` one proposition, whatever the
//! graph holds. A relation beside that of the triples names what each node
//! is for, so one term has one node and the chase ends. [`Triples`] owns the
//! labels.
//!
//! [`Program::of_rules`] states a graph with the [`RifRules`] of a caller
//! in place of a profile, over the same relation. A triple of the graph is
//! a [`Frame`]. The rules create no node, so the evaluator closes them, and
//! [`Program::ruled`] counts the conclusions of each by its position.
//!
//! A closure of a profile is bounded in five ways. [`Profile::fragment`]
//! names each bound of the regime that it covers, and [`Withheld`] counts
//! the conclusions left out of the output:
//!
//! - The RDF and RDFS regimes have axioms for every `rdf:_n`. A program
//!   holds those of the `rdf:_n` the graph names. What follows only from
//!   the others is left out, and it can be a triple that names no `rdf:_n`.
//! - A literal or a triple term has one node, and not one for each of its
//!   triples. The patterns of the specification are informative and leave
//!   the number open. The results for each triple follow by simple
//!   entailment.
//! - The closure is taken over triples with any term in any place. RDF
//!   syntax admits only some of them, and the output holds those alone.
//! - A triple term is one constant and states no triple. `rdfD2` types its
//!   predicate as a property and `rdfs4` its terms as resources. Only the
//!   rules that put a node inside it also read those terms.
//! - Only D reads values. It records the membership of each admitted
//! - D and OWL RL read the values of admitted literal objects. OWL RL
//!   reports a [`Clash`] for a checked false head. No profile establishes
//!   unrestricted consistency.
//!
//! Language tags compare without regard to ASCII case. The literals
//! `"x"@en` and `"x"@EN` name one constant and join in rules. The lexical
//! form, datatype and base direction must match exactly.
//!
//! RDF and RDFS recognize `rdf:langString`, `rdf:dirLangString` and
//! `xsd:string`. D and OWL RL use [`Datatype::ALL`] with each
//! [restriction](Datatype::restriction).

#![no_std]

extern crate alloc;

mod output;
mod program;
mod results;
mod rif;
mod rules;

pub use entailkit_rdf::{Built, Direction, Literal, Term, Triple};
pub use entailkit_theories::Datatype;
pub use output::Triples;
pub use program::{Boundary, GraphFault, Program, Unread, same_graph};
pub use results::{Clash, Fired, Matched, Results, Tally, Withheld};
pub use rif::{Frame, RifFault, RifRule, RifRules, RifTerm};
pub use rules::{Profile, Rule, SPECIFICATION};
