// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Interned typed terms with binders up to fourth order.
//!
//! A [`TermStore`] holds sorts, types, symbols, variables and terms. Every
//! term in a store is well typed: [`TermStore::apply`] refuses an argument
//! of the wrong type, and [`TermStore::arrow`] refuses a type above
//! [`MAX_ORDER`].
//!
//! Terms are locally nameless. A caller builds a term over free variables
//! and binds one with [`TermStore::lambda`] or several with
//! [`TermStore::close`]. Bound variables are positions, so two terms that
//! differ only in the names of their bound variables are one term, and two
//! variables that share a name stay distinct.
//!
//! A term with no free variable has a content [`entailkit_core::Digest`] that
//! depends on names and structure and never on the order of insertion.

#![no_std]

extern crate alloc;

mod error;
mod store;
mod types;

pub use error::TermError;
pub use store::{Addition, SymbolId, Term, TermId, TermStore, VariableId};
pub use types::{MAX_ORDER, SortId, Type, TypeId};
