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

/// An RDF literal. Equality ignores ASCII case in the language tag alone.
#[derive(Debug, Clone, Copy, Eq)]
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

impl PartialEq for Literal<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.lexical == other.lexical
            && self.datatype == other.datatype
            && self.direction == other.direction
            && match (self.language, other.language) {
                (Some(left), Some(right)) => left.eq_ignore_ascii_case(right),
                (None, None) => true,
                _ => false,
            }
    }
}

/// An RDF 1.2 term.
///
/// A term borrows its text. Comparing and formatting a triple term follow
/// its nesting.
#[derive(Debug, Clone, Copy, Eq)]
#[cfg_attr(not(feature = "construction-exercise"), derive(PartialEq))]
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
    /// A triple term with a blank node in place of a term inside it. It is
    /// equal to the triple term of the same content.
    ///
    /// Only a build with the `construction-exercise` feature has this case.
    #[cfg(feature = "construction-exercise")]
    Built(Built<'a>),
}

impl<'a> Term<'a> {
    /// The content of a triple term, or `None` for another term.
    pub(crate) const fn content(self) -> Option<Triple<'a>> {
        match self {
            Self::Triple(inner) => Some(*inner),
            #[cfg(feature = "construction-exercise")]
            Self::Built(built) => Some(built.triple()),
            Self::Iri(_) | Self::Blank(_) | Self::Literal(_) => None,
        }
    }
}

#[cfg(feature = "construction-exercise")]
impl PartialEq for Term<'_> {
    fn eq(&self, other: &Self) -> bool {
        match (*self, *other) {
            (Self::Iri(left), Self::Iri(right)) | (Self::Blank(left), Self::Blank(right)) => {
                left == right
            }
            (Self::Literal(left), Self::Literal(right)) => left == right,
            (left, right) => match (left.content(), right.content()) {
                (Some(left), Some(right)) => left == right,
                _ => false,
            },
        }
    }
}

/// A triple term with a blank node in place of one of the objects that it
/// nests.
///
/// It borrows the triple term it is made from, so it holds no nested value of
/// its own at any depth.
///
/// Only a build with the `construction-exercise` feature has this type.
#[cfg(feature = "construction-exercise")]
#[derive(Debug, Clone, Copy)]
pub struct Built<'a> {
    /// The content of the triple term it is made from.
    pub within: &'a Triple<'a>,
    /// The number of triple terms inside that one that the replaced object
    /// lies in. Zero names the object of `within`. A number above the depth of
    /// the nesting names the innermost object.
    pub depth: usize,
    /// The label of the blank node.
    pub node: &'a str,
}

#[cfg(feature = "construction-exercise")]
impl<'a> Built<'a> {
    /// The content of the triple term.
    #[must_use]
    pub const fn triple(self) -> Triple<'a> {
        let Self {
            within,
            depth,
            node,
        } = self;
        let below = depth.saturating_sub(1);
        let object = match within.object {
            Term::Triple(within) if depth > 0 => Term::Built(Self {
                within,
                depth: below,
                node,
            }),
            // The node of the inner term lies as deep as the replaced object
            // or deeper, so this one takes its place.
            Term::Built(inner) if depth > 0 => Term::Built(Self {
                within: inner.within,
                depth: if below < inner.depth {
                    below
                } else {
                    inner.depth
                },
                node,
            }),
            _ => Term::Blank(node),
        };
        Triple {
            subject: within.subject,
            predicate: within.predicate,
            object,
        }
    }
}

#[cfg(feature = "construction-exercise")]
impl PartialEq for Built<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.triple() == other.triple()
    }
}

#[cfg(feature = "construction-exercise")]
impl Eq for Built<'_> {}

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
