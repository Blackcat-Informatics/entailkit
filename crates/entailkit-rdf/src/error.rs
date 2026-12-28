// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Why a triple is not read.

use core::fmt;

use entailkit_core::{HandleError, Kind};
use thin_rust_error::StructuredError;

/// Why a triple is not read into a draft.
///
/// The path of the diagnostic names the triple by its position in the
/// graph, and the subject or the object when one of them is at fault. A
/// part of a triple term is named below the object that holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphError {
    /// The predicate has no binding. The predicate of a triple term has no
    /// binding to a relation.
    Unbound,
    /// The predicate has more than one binding.
    Ambiguous,
    /// The term is of a kind its position does not read. A relation reads
    /// identifiers, and a reifier is an identifier or a blank node.
    Term,
    /// The object of a reifying triple is not a triple term.
    NotTripleTerm,
    /// The object of a scope annotation names no scope of the binding.
    UnboundScope,
    /// The object of a scope annotation names more than one scope of the
    /// binding.
    AmbiguousScope,
    /// The subject of a scope annotation reifies nothing in the graph.
    NotReifier,
    /// The draft holds as many declarations of one kind as a handle can
    /// name.
    Draft(HandleError),
}

impl GraphError {
    /// The kind of the diagnostic that reports this error.
    pub(crate) const fn kind(self) -> Kind {
        match self {
            Self::Unbound | Self::Term | Self::UnboundScope => Kind::Unsupported,
            Self::Ambiguous | Self::NotTripleTerm | Self::AmbiguousScope | Self::NotReifier => {
                Kind::InvalidInput
            }
            Self::Draft(_) => Kind::LimitExceeded,
        }
    }
}

impl fmt::Display for GraphError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::Unbound => "the predicate has no binding",
            Self::Ambiguous => "the predicate has more than one binding",
            Self::Term => "the term is of a kind its position does not read",
            Self::NotTripleTerm => "the object of a reifying triple is not a triple term",
            Self::UnboundScope => "the object of a scope annotation names no scope",
            Self::AmbiguousScope => "the object of a scope annotation names more than one scope",
            Self::NotReifier => "the subject of a scope annotation reifies nothing",
            Self::Draft(error) => return error.fmt(formatter),
        };
        formatter.write_str(text)
    }
}

impl core::error::Error for GraphError {}

impl StructuredError for GraphError {
    thin_rust_error::error_visit! {
        Unbound => "graph-unbound" {},
        Ambiguous => "graph-ambiguous" {},
        Term => "graph-term" {},
        NotTripleTerm => "graph-not-triple-term" {},
        UnboundScope => "graph-unbound-scope" {},
        AmbiguousScope => "graph-ambiguous-scope" {},
        NotReifier => "graph-not-reifier" {},
        Draft(error) => "graph-draft" { "cause" => Cause(error) },
    }
}
