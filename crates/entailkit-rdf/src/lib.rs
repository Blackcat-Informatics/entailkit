// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Borrowed RDF 1.2 views and their reading into typed theories.
//!
//! RDF 1.2 is the inspectable representation of what the engine reasons
//! about. A caller holds a graph as [`Triple`]s over [`Term`]s that borrow
//! its text. A [`Binding`] gives the identifiers of the graph their meaning
//! in a [`TheoryDraft`](entailkit_ir::TheoryDraft): the relation each
//! predicate states, the predicate that links a reifier to its triple term,
//! the predicate that annotates a reifier with a scope, and the scope each
//! annotation names. The package holds no vocabulary and no parser, and it
//! opens no file.
//!
//! [`elaborate`] reads a graph into a draft as constants and claims, and
//! [`question`] states the question whether a triple holds. The draft is
//! the one a native caller builds, so a theory read from a graph and a
//! native statement of the same declarations have one snapshot identity,
//! and a completed attempt returns the same answer and the same evidence
//! identities in both.
//!
//! A triple term asserts nothing by being a term. A triple of the graph is
//! asserted in the scope of the graph. A triple term is asserted only in
//! the scopes that annotate its reifier, and a reifier with no scope
//! annotation leaves it quoted. A triple that the binding does not cover
//! is reported with its position and is never dropped.
//!
//! The reading covers relations over individuals that identifiers name. A
//! blank node, a literal and a triple term are not read as an operand of a
//! relation, and a graph states no rule.

#![no_std]

extern crate alloc;

mod binding;
mod elaborate;
mod error;
mod view;

pub use binding::{Binding, Relation};
pub use elaborate::{elaborate, question};
pub use error::GraphError;
#[cfg(feature = "construction-exercise")]
pub use view::Built;
pub use view::{Direction, Literal, Term, Triple};
