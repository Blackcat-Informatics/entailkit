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
//! A closure is bounded in five ways. [`Profile::fragment`] names each bound
//! of the regime that it covers, and [`Withheld`] counts the conclusions
//! left out of the output:
//!
//! - The RDF and RDFS regimes have axioms for every `rdf:_n`. A program
//!   holds those of the `rdf:_n` the graph names. What follows only from
//!   the others is left out, and it can be a triple that names no `rdf:_n`.
//! - The rules `rdfD1`, `rdfD1a`, `rdfs14` and `rdfs14a` conclude about a
//!   new blank node, and no profile runs them.
//! - The closure is taken over triples with any term in any place. RDF
//!   syntax admits only some of them, and the output holds those alone.
//! - A triple term is one constant. No rule reads the terms inside it, so
//!   `rdfD2` does not type its predicate as a property and `rdfs4` does not
//!   type its terms as resources, unless a triple of the closure outside it
//!   gives them the type.
//! - No rule reads the value of a literal, and none concludes that a graph
//!   is inconsistent. An inconsistent graph has the closure of its rules.
//!
//! Terms are compared by their text, as [`Literal`] compares. RDF 1.2 takes
//! two language tags that differ only in case as one tag, and this package
//! takes them as two: `"x"@en` and `"x"@EN` are two literals, so triples
//! that differ only there are listed and counted apart, and no rule joins
//! one with the other. A caller that spells each tag in one way has the
//! literals of RDF 1.2. A fragment does not name this limit.
//!
//! The recognized datatypes are `rdf:langString`, `rdf:dirLangString` and
//! `xsd:string`.

#![no_std]

extern crate alloc;

mod output;
mod program;
mod results;
mod rules;

pub use entailkit_rdf::{Direction, Literal, Term, Triple};
pub use output::Triples;
pub use program::{GraphFault, Program, Unread};
pub use results::{Fired, Results, Tally, Withheld};
pub use rules::{Profile, Rule, SPECIFICATION};
