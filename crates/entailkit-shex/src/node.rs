// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Node constraints, and the regular expression capability that a host grants
//! for the `pattern` facet.

use alloc::boxed::Box;
use core::fmt::Debug;

use entailkit_core::Digest;
use entailkit_rdf::Term;

/// The kind of node that a constraint requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeKind {
    /// An IRI.
    Iri,
    /// A blank node.
    Blank,
    /// Any term but a literal: an IRI, a blank node or a triple term.
    NonLiteral,
    /// A literal.
    Literal,
}

/// The `pattern` facet of a node constraint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternFacet {
    /// The `XPath` regular expression.
    pub source: Box<str>,
    /// Its `XPath` flags.
    pub flags: Box<str>,
}

/// What a node must be, whatever its neighbourhood. Every stated part has to
/// hold. The string facets read the lexical form of a literal, the text of an
/// IRI or the label of a blank node, and count Unicode code points. A triple
/// term has no such string.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeConstraint {
    /// The kind of the node.
    pub kind: Option<NodeKind>,
    /// The exact length of the string.
    pub length: Option<u64>,
    /// The least length of the string.
    pub min_length: Option<u64>,
    /// The greatest length of the string.
    pub max_length: Option<u64>,
    /// The expression that the string must match.
    pub pattern: Option<PatternFacet>,
}

impl NodeConstraint {
    /// Whether the node satisfies the constraint. `pattern` is the prepared
    /// form of the constraint's pattern facet.
    pub(crate) fn satisfies(
        &self,
        node: &Term<'_>,
        pattern: Option<&dyn Pattern>,
    ) -> Result<bool, PatternFault> {
        let (kind, text) = match node {
            Term::Iri(text) => (Some(NodeKind::Iri), Some(*text)),
            Term::Blank(label) => (Some(NodeKind::Blank), Some(*label)),
            Term::Literal(literal) => (Some(NodeKind::Literal), Some(literal.lexical)),
            Term::Triple(_) | Term::Built(_) => (None, None),
        };
        let kind_holds = match self.kind {
            None => true,
            Some(NodeKind::NonLiteral) => kind != Some(NodeKind::Literal),
            Some(wanted) => kind == Some(wanted),
        };
        if !kind_holds {
            return Ok(false);
        }
        let lengths = [self.length, self.min_length, self.max_length];
        if lengths == [None; 3] && self.pattern.is_none() {
            return Ok(true);
        }
        let Some(text) = text else { return Ok(false) };
        let count = text.chars().count() as u64;
        if self.length.is_some_and(|length| count != length)
            || self.min_length.is_some_and(|least| count < least)
            || self.max_length.is_some_and(|most| count > most)
        {
            return Ok(false);
        }
        match (&self.pattern, pattern) {
            (None, _) => Ok(true),
            (Some(_), Some(pattern)) => pattern.matches(text),
            (Some(_), None) => Err(PatternFault::Unprepared),
        }
    }
}

/// A regular expression engine that the host grants for the `pattern` facet.
///
/// An implementation has the semantics of `fn:matches` of `XPath` and `XQuery`
/// Functions and Operators 3.1: the expression syntax of XML Schema with the
/// `XPath` extensions, a match anywhere in the string unless the expression
/// anchors it, and the flags `s`, `m`, `i`, `x` and `q`. An expression or a
/// flag that an implementation does not support is a fault, never a different
/// answer.
pub trait Patterns {
    /// Identifies the engine and every setting that can change an answer or a
    /// fault. Two engines with one identity give the same results.
    fn identity(&self) -> Digest;

    /// Prepares an expression for matching.
    ///
    /// # Errors
    ///
    /// Returns a fault for an expression or flag that is not valid or not
    /// supported.
    fn prepare(&self, source: &str, flags: &str) -> Result<Box<dyn Pattern>, PatternFault>;
}

/// A prepared regular expression.
pub trait Pattern: Debug {
    /// Whether the expression matches the string.
    ///
    /// # Errors
    ///
    /// Returns a fault when the engine cannot decide within its limits.
    fn matches(&self, value: &str) -> Result<bool, PatternFault>;
}

/// Why an expression gives no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternFault {
    /// The expression or a flag is not valid.
    Invalid,
    /// The engine does not support the expression or a flag.
    Unsupported,
    /// The engine reached one of its limits.
    Limit,
    /// The plan holds no prepared form of the expression.
    Unprepared,
}
