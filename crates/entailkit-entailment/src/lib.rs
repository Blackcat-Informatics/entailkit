// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Materialization of an RDF 1.2 graph under an entailment regime.
//!
//! A [`Profile`] names a regime and the rules that run under it: simple
//! entailment, RDF, RDFS, or the six RDFS rules of [`Profile::RdfsSix`].
//! [`Program::read`] states a graph, the axioms and the rules of a profile
//! as one typed theory over a relation of three operands. The rules of RDFS
//! quantify over predicates, so a predicate is an operand like the subject
//! and the object. Every term of the graph is one constant, a blank node, a
//! literal and a triple term included.
//!
//! [`Program::derive`] proposes the closure through the Datalog evaluator,
//! and [`Program::results`] reads the triples and a [`Tally`] from a closure
//! that a checker accepted. The package decides nothing and calls no
//! checker.
//!
//! A run is bounded in four ways, and each is stated in its results:
//!
//! - The RDF and RDFS regimes have axioms for every `rdf:_n`. A program
//!   holds those of the `rdf:_n` the graph names.
//! - The rules `rdfD1`, `rdfD1a`, `rdfs14` and `rdfs14a` conclude about a
//!   new blank node, and no profile runs them.
//! - The closure is taken over triples with any term in any place. RDF
//!   syntax admits only some of them, and [`Withheld`] counts the rest.
//! - A triple term is one constant. No rule reads the terms inside it.
//!
//! The recognized datatypes are `rdf:langString`, `rdf:dirLangString` and
//! `xsd:string`. No rule reads the value of a literal, and none concludes
//! that a graph is inconsistent.

#![no_std]

extern crate alloc;

mod program;
mod results;
mod rules;

pub use entailkit_rdf::{Direction, Literal, Term, Triple};
pub use program::{GraphFault, Program, Unread};
pub use results::{Fired, Results, Tally, Withheld};
pub use rules::{Profile, Rule, SPECIFICATION};
