// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Typed theory representation with an occurrence table.
//!
//! A caller states a theory in a [`TheoryDraft`]: sorts, types, symbols,
//! variables, terms, scopes, rules, claims and queries. The draft checks
//! nothing. [`compile`] checks every symbol, rule, claim and query and
//! everything they reach, under a contract and resource ceilings. It
//! returns an immutable [`PreparedTheory`], or the diagnostics of the
//! faults it found, each with the path of the part at fault. A term that no
//! rule, claim or query reaches is not part of the theory and is not
//! checked.
//!
//! A prepared theory holds interned content, the [`Occurrence`] of every
//! use of a term, and a snapshot identity that does not depend on the order
//! of declaration.
//!
//! The module [`finite`] reads closed first-order sentences with a finite
//! structure to evaluate them in.

#![no_std]

extern crate alloc;

mod compile;
mod draft;
mod error;
pub mod finite;
mod theory;

pub use compile::compile;
pub use draft::{
    Force, Literal, Part, Premise, QueryRef, ScopeRef, Sign, SortRef, SymbolRef, TermRef,
    TheoryDraft, TypeRef, VariableRef,
};
pub use error::{ConstructionFault, Fragment, TheoryError, Unprepared};
pub use theory::{
    Claim, Occurrence, OccurrenceId, Operand, Port, PreparedTheory, Query, Rule, ScopeId,
    SignedAtom, Site,
};
