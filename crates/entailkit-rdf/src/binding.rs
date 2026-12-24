// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! What the identifiers of a graph mean in a draft.

use entailkit_core::SourceRef;
use entailkit_ir::{ScopeRef, SymbolRef, TypeRef};

/// The relation a predicate states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Relation<'a> {
    /// The identifier of the predicate.
    pub predicate: &'a str,
    /// The relation symbol of the draft. It applies to the subject and
    /// then to the object.
    pub symbol: SymbolRef,
    /// The type of the subject.
    pub subject: TypeRef,
    /// The type of the object.
    pub object: TypeRef,
}

/// How a graph is read into a draft.
///
/// A binding names every identifier with a meaning: the package holds no
/// vocabulary of its own. Its handles are those of the draft the graph is
/// read into.
#[derive(Debug, Clone, Copy)]
pub struct Binding<'a> {
    /// The relation each predicate states.
    pub relations: &'a [Relation<'a>],
    /// The predicate that links a reifier to the triple term it reifies.
    pub reifies: &'a str,
    /// The predicate that annotates a reifier with a scope.
    pub scope: &'a str,
    /// The scope each object of a scope annotation names.
    pub scopes: &'a [(&'a str, ScopeRef)],
    /// The scope in which the graph asserts its triples.
    pub graph: ScopeRef,
    /// The source that every claim read from the graph cites.
    pub source: &'a SourceRef,
}
