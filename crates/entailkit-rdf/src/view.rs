// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! RDF 1.2 terms and triples that borrow the text of the caller.

/// The base direction of a literal with a language tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// The text reads from left to right.
    LeftToRight,
    /// The text reads from right to left.
    RightToLeft,
}

/// An RDF literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Literal<'a> {
    /// The lexical form.
    pub lexical: &'a str,
    /// The identifier of the datatype.
    pub datatype: &'a str,
    /// The language tag, for a literal that has one.
    pub language: Option<&'a str>,
    /// The base direction, for a literal that has one.
    pub direction: Option<Direction>,
}

/// An RDF 1.2 term.
///
/// A term borrows its text. Comparing and formatting a triple term follow
/// its nesting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Term<'a> {
    /// An identifier.
    Iri(&'a str),
    /// A blank node, by its label in the graph.
    Blank(&'a str),
    /// A literal.
    Literal(Literal<'a>),
    /// A triple term: a triple used as a term. It is not asserted by being
    /// used.
    Triple(&'a Triple<'a>),
}

/// An RDF 1.2 triple, or the content of a triple term.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Triple<'a> {
    /// The subject.
    pub subject: Term<'a>,
    /// The identifier of the predicate.
    pub predicate: &'a str,
    /// The object.
    pub object: Term<'a>,
}
