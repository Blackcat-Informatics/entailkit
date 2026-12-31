// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Node constraints with their facets and value sets, and the regular
//! expression capability that a host grants for the `pattern` facet.

use alloc::boxed::Box;
use core::cmp::Ordering;
use core::fmt::Debug;
use core::mem::size_of;

use entailkit_core::{Digest, KeyWriter, Sha256, bytes_of};
use entailkit_rdf::{Direction, Literal, Term};
use entailkit_theories::{Datatype, Number, Unread, Value};

use crate::syntax::text;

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

/// The kind of number that a numeric bound states.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundKind {
    /// Digits with an optional sign.
    Integer,
    /// Digits with an optional sign and a decimal point.
    Decimal,
    /// A number with an exponent, or an infinity.
    Double,
}

/// A numeric bound, kept as written. An integer or decimal bound is exact at
/// any size. A double bound has the value of the nearest double.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bound {
    /// The kind of number.
    pub kind: BoundKind,
    /// The number as written.
    pub lexical: Box<str>,
}

impl Bound {
    /// The number that the bound states, or `None` when its text is not a
    /// number of its kind.
    pub(crate) fn number(&self) -> Option<Number<'_>> {
        let datatype = match self.kind {
            BoundKind::Integer => Datatype::Integer,
            BoundKind::Decimal => Datatype::Decimal,
            BoundKind::Double => Datatype::Double,
        };
        let number = Number::read(datatype, &self.lexical).ok().flatten();
        // A value that is not a number has no order, also not to itself.
        number.filter(|number| number.compare(number).is_some())
    }
}

/// The terms that a stem ranges over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    /// IRIs, by their text.
    Iri,
    /// Literals, by their lexical form.
    Literal,
    /// Literals with a language tag, by the tag. A stem matches the whole tag
    /// or a prefix of it that ends before a hyphen, without regard to case.
    Language,
}

/// What a stem leaves out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exclusion {
    /// The one text.
    Exact(Box<str>),
    /// Every text with the stem.
    Stem(Box<str>),
}

/// A member of a value set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Member {
    /// The IRI.
    Iri(Box<str>),
    /// The literal, by its identity as an RDF term.
    Literal {
        /// The lexical form.
        lexical: Box<str>,
        /// The identifier of the datatype.
        datatype: Box<str>,
        /// The language tag.
        language: Option<Box<str>>,
        /// The base direction.
        direction: Option<Direction>,
    },
    /// Every literal with the language tag.
    Language(Box<str>),
    /// The terms of a space whose text has a stem, apart from some.
    Stem {
        /// The space.
        space: Space,
        /// The stem, or `None` for every term of the space.
        stem: Option<Box<str>>,
        /// What is left out.
        except: Box<[Exclusion]>,
    },
}

/// What a node must be, whatever its neighbourhood. Every stated part has to
/// hold. The string facets read the lexical form of a literal, the text of an
/// IRI or the label of a blank node, and count Unicode code points. A triple
/// term has no such string. The numeric facets need a literal of a numeric
/// datatype whose lexical form is valid.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeConstraint {
    /// The kind of the node.
    pub kind: Option<NodeKind>,
    /// The datatype of the literal. The lexical form has to be valid when
    /// SPARQL has operators on the datatype.
    pub datatype: Option<Box<str>>,
    /// The exact length of the string.
    pub length: Option<u64>,
    /// The least length of the string.
    pub min_length: Option<u64>,
    /// The greatest length of the string.
    pub max_length: Option<u64>,
    /// The expression that the string must match.
    pub pattern: Option<PatternFacet>,
    /// The least value.
    pub min_inclusive: Option<Bound>,
    /// The value that the node has to exceed.
    pub min_exclusive: Option<Bound>,
    /// The greatest value.
    pub max_inclusive: Option<Bound>,
    /// The value that the node has to stay below.
    pub max_exclusive: Option<Bound>,
    /// The most digits of a decimal value, without leading zeros of its whole
    /// part and trailing zeros of its fraction.
    pub total_digits: Option<u64>,
    /// The most digits of its fraction, without trailing zeros.
    pub fraction_digits: Option<u64>,
    /// The values, one of which the node has to be.
    pub values: Option<Box<[Member]>>,
}

/// The first part of a node constraint that a node breaks. The parts are
/// read in this order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Facet {
    /// The kind.
    Kind,
    /// The datatype, or a lexical form that is not valid for it.
    Datatype,
    /// The exact length.
    Length,
    /// The least length.
    MinLength,
    /// The greatest length.
    MaxLength,
    /// The pattern.
    Pattern,
    /// A numeric facet on a node that is not a valid number.
    Numeric,
    /// The least value.
    MinInclusive,
    /// The value to exceed.
    MinExclusive,
    /// The greatest value.
    MaxInclusive,
    /// The value to stay below.
    MaxExclusive,
    /// The digits.
    TotalDigits,
    /// The digits of the fraction.
    FractionDigits,
    /// The values.
    Values,
}

/// Why a node constraint gives no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unanswered {
    Pattern(PatternFault),
    /// The value of the literal is outside what the library reads.
    Value,
}

impl NodeConstraint {
    pub(crate) fn bounds(&self) -> impl Iterator<Item = &Bound> {
        self.ranges().into_iter().filter_map(|(_, bound, _)| bound)
    }

    /// The range facets, each with the orders of a value to the bound that it
    /// admits.
    const fn ranges(&self) -> [(Facet, Option<&Bound>, [Ordering; 2]); 4] {
        use Ordering::{Equal, Greater, Less};
        [
            (
                Facet::MinInclusive,
                self.min_inclusive.as_ref(),
                [Greater, Equal],
            ),
            (
                Facet::MinExclusive,
                self.min_exclusive.as_ref(),
                [Greater; 2],
            ),
            (
                Facet::MaxInclusive,
                self.max_inclusive.as_ref(),
                [Less, Equal],
            ),
            (Facet::MaxExclusive, self.max_exclusive.as_ref(), [Less; 2]),
        ]
    }

    /// The first part that the node breaks, or `None` when it satisfies the
    /// constraint. `pattern` is the prepared form of the pattern facet.
    pub(crate) fn broken(
        &self,
        node: &Term<'_>,
        pattern: Option<&dyn Pattern>,
    ) -> Result<Option<Facet>, Unanswered> {
        if !self.kind_holds(node) {
            return Ok(Some(Facet::Kind));
        }
        if let Some(datatype) = &self.datatype
            && !datatype_holds(datatype, node)?
        {
            return Ok(Some(Facet::Datatype));
        }
        if let Some(facet) = self.broken_text(node, pattern)? {
            return Ok(Some(facet));
        }
        if let Some(facet) = self.broken_number(node)? {
            return Ok(Some(facet));
        }
        let listed = |values: &[Member]| values.iter().any(|value| value.holds(node));
        let outside = self.values.as_deref().is_some_and(|values| !listed(values));
        Ok(outside.then_some(Facet::Values))
    }

    fn kind_holds(&self, node: &Term<'_>) -> bool {
        match self.kind {
            None => true,
            Some(NodeKind::Iri) => matches!(node, Term::Iri(_)),
            Some(NodeKind::Blank) => matches!(node, Term::Blank(_)),
            Some(NodeKind::Literal) => matches!(node, Term::Literal(_)),
            Some(NodeKind::NonLiteral) => !matches!(node, Term::Literal(_)),
        }
    }

    fn broken_text(
        &self,
        node: &Term<'_>,
        pattern: Option<&dyn Pattern>,
    ) -> Result<Option<Facet>, Unanswered> {
        let lengths = [
            (Facet::Length, self.length),
            (Facet::MinLength, self.min_length),
            (Facet::MaxLength, self.max_length),
        ];
        let stated = lengths.iter().find(|(_, length)| length.is_some());
        let first = stated.map_or(Facet::Pattern, |&(facet, _)| facet);
        if stated.is_none() && self.pattern.is_none() {
            return Ok(None);
        }
        let text = match node {
            Term::Iri(text) | Term::Blank(text) => *text,
            Term::Literal(literal) => literal.lexical,
            Term::Triple(_) | Term::Built(_) => return Ok(Some(first)),
        };
        if stated.is_some() {
            let count = text.chars().count() as u64;
            for (facet, length) in lengths {
                let holds = length.is_none_or(|length| match facet {
                    Facet::Length => count == length,
                    Facet::MinLength => count >= length,
                    _ => count <= length,
                });
                if !holds {
                    return Ok(Some(facet));
                }
            }
        }
        if self.pattern.is_none() {
            return Ok(None);
        }
        let prepared = pattern.ok_or(Unanswered::Pattern(PatternFault::Unprepared))?;
        let matched = prepared.matches(text).map_err(Unanswered::Pattern)?;
        Ok((!matched).then_some(Facet::Pattern))
    }

    fn broken_number(&self, node: &Term<'_>) -> Result<Option<Facet>, Unanswered> {
        let digits = [
            (Facet::TotalDigits, self.total_digits),
            (Facet::FractionDigits, self.fraction_digits),
        ];
        let counted = digits.iter().any(|(_, most)| most.is_some());
        if !counted && self.bounds().next().is_none() {
            return Ok(None);
        }
        let Some(number) = number(node)? else {
            return Ok(Some(Facet::Numeric));
        };
        for (facet, bound, admitted) in self.ranges() {
            let Some(bound) = bound else { continue };
            let order = bound.number().and_then(|bound| number.compare(&bound));
            if !order.is_some_and(|order| admitted.contains(&order)) {
                return Ok(Some(facet));
            }
        }
        for (facet, most) in digits {
            let Some(most) = most else { continue };
            let within = number.digits().is_some_and(|(total, fraction)| {
                let count = if facet == Facet::TotalDigits {
                    total
                } else {
                    fraction
                };
                count as u64 <= most
            });
            if !within {
                return Ok(Some(facet));
            }
        }
        Ok(None)
    }

    /// The number of entries that a check of the value set may scan: each
    /// member, and each exclusion of a stem.
    pub(crate) fn members(&self) -> usize {
        self.values
            .iter()
            .flatten()
            .map(|member| match member {
                Member::Stem { except, .. } => 1 + except.len(),
                _ => 1,
            })
            .fold(0, usize::saturating_add)
    }

    /// The bytes that the texts and the lists of the constraint request.
    pub(crate) fn memory(&self) -> u64 {
        let pattern = self.pattern.as_ref();
        let texts = [
            self.datatype.as_ref().map_or(0, |text| text.len()),
            pattern.map_or(0, |facet| facet.source.len() + facet.flags.len()),
        ];
        let bounds = self.bounds().map(|bound| bound.lexical.len());
        let values = self.values.iter().flatten().map(Member::memory);
        let texts = texts.into_iter().chain(bounds).map(|length| length as u64);
        texts.chain(values).fold(0, u64::saturating_add)
    }
}

/// The spelling of the positive infinity that `XML` Schema 1.0 lacks. `ShEx`
/// 2.1 validation follows that edition.
const SIGNED_INFINITY: &str = "+INF";

/// Whether a node is a literal of a datatype, with a valid lexical form when
/// SPARQL has operators on the datatype.
fn datatype_holds(datatype: &str, node: &Term<'_>) -> Result<bool, Unanswered> {
    use Datatype as D;
    let Term::Literal(literal) = node else {
        return Ok(false);
    };
    if literal.datatype != datatype {
        return Ok(false);
    }
    let Some(known) = D::named(datatype) else {
        return Ok(true);
    };
    let checked = known.is_numeric()
        || matches!(
            known,
            D::Boolean | D::String | D::NormalizedString | D::Token | D::DateTime
        );
    if !checked {
        return Ok(true);
    }
    match Value::read(known, literal.lexical) {
        Ok(_) => Ok(literal.lexical != SIGNED_INFINITY || !known.is_floating()),
        Err(Unread::IllTyped) => Ok(false),
        Err(Unread::Restricted) => Err(Unanswered::Value),
    }
}

/// The number that a node is, or `None` when it is not a valid one.
fn number<'a>(node: &Term<'a>) -> Result<Option<Number<'a>>, Unanswered> {
    let Term::Literal(literal) = node else {
        return Ok(None);
    };
    if literal.lexical == SIGNED_INFINITY {
        return Ok(None);
    }
    let Some(datatype) = Datatype::named(literal.datatype) else {
        return Ok(None);
    };
    match Number::read(datatype, literal.lexical) {
        Ok(number) => Ok(number),
        Err(Unread::IllTyped) => Ok(None),
        Err(Unread::Restricted) => Err(Unanswered::Value),
    }
}

impl Member {
    fn holds(&self, node: &Term<'_>) -> bool {
        match (self, node) {
            (Self::Iri(iri), Term::Iri(text)) => **iri == **text,
            (
                Self::Literal {
                    lexical,
                    datatype,
                    language,
                    direction,
                },
                Term::Literal(literal),
            ) => {
                *literal
                    == Literal {
                        lexical,
                        datatype,
                        language: language.as_deref(),
                        direction: *direction,
                    }
            }
            (Self::Language(tag), Term::Literal(literal)) => literal
                .language
                .is_some_and(|language| language.eq_ignore_ascii_case(tag)),
            (
                Self::Stem {
                    space,
                    stem,
                    except,
                },
                node,
            ) => {
                let text = match (space, node) {
                    (Space::Iri, Term::Iri(text)) => Some(*text),
                    (Space::Literal, Term::Literal(literal)) => Some(literal.lexical),
                    (Space::Language, Term::Literal(literal)) => literal.language,
                    _ => None,
                };
                text.is_some_and(|text| {
                    stem.as_ref().is_none_or(|stem| space.has(text, stem))
                        && !except.iter().any(|except| match except {
                            Exclusion::Exact(other) => space.same(text, other),
                            Exclusion::Stem(stem) => space.has(text, stem),
                        })
                })
            }
            _ => false,
        }
    }

    fn write<E>(
        &self,
        key: &mut KeyWriter<Sha256>,
        step: &mut dyn FnMut() -> Result<(), E>,
    ) -> Result<(), E> {
        match self {
            Self::Iri(iri) => {
                key.uint(1).text(iri);
            }
            Self::Literal {
                lexical,
                datatype,
                language,
                direction,
            } => {
                key.uint(2).text(lexical).text(datatype);
                text(key, language.as_deref());
                key.uint(match direction {
                    None => 0,
                    Some(Direction::LeftToRight) => 1,
                    Some(Direction::RightToLeft) => 2,
                });
            }
            Self::Language(tag) => {
                key.uint(3).text(tag);
            }
            Self::Stem {
                space,
                stem,
                except,
            } => {
                key.uint(match space {
                    Space::Iri => 4,
                    Space::Literal => 5,
                    Space::Language => 6,
                });
                text(key, stem.as_deref());
                key.uint(except.len() as u64);
                for except in except {
                    step()?;
                    match except {
                        Exclusion::Exact(other) => key.uint(1).text(other),
                        Exclusion::Stem(prefix) => key.uint(2).text(prefix),
                    };
                }
            }
        }
        Ok(())
    }

    fn memory(&self) -> u64 {
        let text = match self {
            Self::Iri(text) | Self::Language(text) => text.len(),
            Self::Literal {
                lexical,
                datatype,
                language,
                ..
            } => lexical.len() + datatype.len() + language.as_ref().map_or(0, |tag| tag.len()),
            Self::Stem { stem, except, .. } => {
                let except = except.iter().map(|except| match except {
                    Exclusion::Exact(text) | Exclusion::Stem(text) => {
                        size_of::<Exclusion>() + text.len()
                    }
                });
                stem.as_ref().map_or(0, |stem| stem.len()) + except.sum::<usize>()
            }
        };
        bytes_of::<Self>(1).saturating_add(text as u64)
    }
}

impl Space {
    fn same(self, text: &str, other: &str) -> bool {
        match self {
            Self::Iri | Self::Literal => text == other,
            Self::Language => text.eq_ignore_ascii_case(other),
        }
    }

    fn has(self, text: &str, stem: &str) -> bool {
        if self != Self::Language {
            return text.starts_with(stem);
        }
        let Some((head, rest)) = text.split_at_checked(stem.len()) else {
            return false;
        };
        stem.is_empty()
            || (head.eq_ignore_ascii_case(stem) && (rest.is_empty() || rest.starts_with('-')))
    }
}

/// Writes the canonical form of a node constraint.
pub(crate) fn write_node<E>(
    key: &mut KeyWriter<Sha256>,
    node: &NodeConstraint,
    step: &mut dyn FnMut() -> Result<(), E>,
) -> Result<(), E> {
    key.uint(match node.kind {
        None => 0,
        Some(NodeKind::Iri) => 1,
        Some(NodeKind::Blank) => 2,
        Some(NodeKind::NonLiteral) => 3,
        Some(NodeKind::Literal) => 4,
    });
    text(key, node.datatype.as_deref());
    for facet in [
        node.length,
        node.min_length,
        node.max_length,
        node.total_digits,
        node.fraction_digits,
    ] {
        match facet {
            Some(value) => key.uint(1).uint(value),
            None => key.uint(0),
        };
    }
    match &node.pattern {
        Some(pattern) => key.uint(1).text(&pattern.source).text(&pattern.flags),
        None => key.uint(0),
    };
    for (_, bound, _) in node.ranges() {
        step()?;
        match bound {
            Some(bound) => {
                let kind = match bound.kind {
                    BoundKind::Integer => 1,
                    BoundKind::Decimal => 2,
                    BoundKind::Double => 3,
                };
                key.uint(kind).text(&bound.lexical)
            }
            None => key.uint(0),
        };
    }
    match &node.values {
        Some(values) => {
            key.uint(1).uint(values.len() as u64);
            for value in values {
                step()?;
                value.write(key, step)?;
            }
        }
        None => {
            key.uint(0);
        }
    }
    Ok(())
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
