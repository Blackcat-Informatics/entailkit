// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Schemas and graphs of the donor as those of `EntailKit`.

use std::collections::BTreeMap;

use entailkit_core::Digest;
use entailkit_rdf::{Literal, Term, Triple};
use entailkit_shex as ek;
use purrdf_core::xsd_regex::{CompiledPattern, compile};
use purrdf_rdf::{DatasetView, GraphMatch, RdfDataset, TermValue};
use purrdf_shex as donor;

const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";
const LANG_STRING: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#langString";

type Made<T> = Result<T, String>;

fn text<E: std::fmt::Debug>(error: E) -> String {
    format!("{error:?}")
}

/// The regular expressions of the donor.
#[derive(Debug)]
pub(crate) struct Engine;

#[derive(Debug)]
struct Compiled(CompiledPattern);

impl ek::Patterns for Engine {
    fn identity(&self) -> Digest {
        Digest::of(b"purrdf-core 5.1.5 xsd_regex")
    }

    fn prepare(&self, source: &str, flags: &str) -> Result<Box<dyn ek::Pattern>, ek::PatternFault> {
        match compile(source, flags) {
            Ok(pattern) => Ok(Box::new(Compiled(pattern))),
            Err(_) => Err(ek::PatternFault::Unsupported),
        }
    }
}

impl ek::Pattern for Compiled {
    fn matches(&self, value: &str) -> Result<bool, ek::PatternFault> {
        Ok(self.0.is_match(value))
    }
}

struct Conversion {
    builder: ek::Builder,
    shapes: BTreeMap<String, ek::ShapeId>,
}

/// Converts a schema, with the actions of a query after its own.
pub(crate) fn schema(from: &donor::Schema, actions: &[donor::SemAct]) -> Made<ek::Schema> {
    let mut to = Conversion {
        builder: ek::Schema::builder(),
        shapes: BTreeMap::new(),
    };
    for import in &from.imports {
        to.builder.import(import);
    }
    for act in from.start_acts.iter().chain(actions) {
        to.builder.start_action(action(act));
    }
    for shape in &from.shapes {
        to.declare(&shape.id)?;
    }
    for shape in &from.shapes {
        let id = to.declare(&shape.id)?;
        if matches!(shape.expr, donor::ShapeExpr::External) {
            to.builder.define_external(id).map_err(text)?;
        } else {
            let expr = to.expr(&shape.expr)?;
            to.builder.define(id, expr).map_err(text)?;
        }
    }
    if let Some(start) = &from.start {
        let start = to.expr(start)?;
        to.builder.start(start).map_err(text)?;
    }
    Ok(to.builder.finish())
}

fn action(from: &donor::SemAct) -> ek::Action {
    ek::Action {
        name: from.name.as_str().into(),
        code: from.code.as_deref().map(Into::into),
    }
}

fn actions(from: &[donor::SemAct]) -> Box<[ek::Action]> {
    from.iter().map(action).collect()
}

impl Conversion {
    fn declare(&mut self, label: &str) -> Made<ek::ShapeId> {
        if let Some(&id) = self.shapes.get(label) {
            return Ok(id);
        }
        let id = self.builder.declare(label).map_err(text)?;
        self.shapes.insert(label.to_owned(), id);
        Ok(id)
    }

    fn exprs(&mut self, from: &[donor::ShapeExpr]) -> Made<Box<[ek::ExprId]>> {
        from.iter().map(|part| self.expr(part)).collect()
    }

    fn expr(&mut self, from: &donor::ShapeExpr) -> Made<ek::ExprId> {
        let to = match from {
            donor::ShapeExpr::And(parts) => ek::ShapeExpr::And(self.exprs(parts)?),
            donor::ShapeExpr::Or(parts) => ek::ShapeExpr::Or(self.exprs(parts)?),
            donor::ShapeExpr::Not(part) => ek::ShapeExpr::Not(self.expr(part)?),
            donor::ShapeExpr::Node(node) => ek::ShapeExpr::Node(constraint(node)),
            donor::ShapeExpr::Shape(shape) => {
                let expression = shape.expression.as_ref();
                ek::ShapeExpr::Shape(ek::Shape {
                    closed: shape.closed == Some(true),
                    extra: shape
                        .extra
                        .iter()
                        .map(|extra| extra.as_str().into())
                        .collect(),
                    expression: expression.map(|triple| self.triple(triple)).transpose()?,
                    actions: actions(&shape.sem_acts),
                })
            }
            donor::ShapeExpr::Ref(label) => ek::ShapeExpr::Ref(self.declare(label)?),
            donor::ShapeExpr::External => return Err("a nested external shape".to_owned()),
        };
        self.builder.expr(to).map_err(text)
    }

    fn triple(&mut self, from: &donor::TripleExpr) -> Made<ek::TripleId> {
        let group = |to: &mut Self, group: &donor::TripleExprGroup| {
            let parts = group.expressions.iter().map(|part| to.triple(part));
            Ok::<_, String>((parts.collect::<Made<Box<_>>>()?, actions(&group.sem_acts)))
        };
        let (label, min, max, to) = match from {
            donor::TripleExpr::EachOf(from) => {
                let (parts, actions) = group(self, from)?;
                let to = ek::TripleExpr::EachOf { parts, actions };
                (&from.id, from.min, from.max, to)
            }
            donor::TripleExpr::OneOf(from) => {
                let (parts, actions) = group(self, from)?;
                let to = ek::TripleExpr::OneOf { parts, actions };
                (&from.id, from.min, from.max, to)
            }
            donor::TripleExpr::TripleConstraint(from) => {
                let value = from.value_expr.as_deref();
                let to = ek::TripleExpr::Constraint {
                    inverse: from.inverse == Some(true),
                    predicate: from.predicate.as_str().into(),
                    value: value.map(|value| self.expr(value)).transpose()?,
                    actions: actions(&from.sem_acts),
                };
                (&from.id, from.min, from.max, to)
            }
            donor::TripleExpr::Ref(label) => {
                let to = ek::TripleExpr::Include(label.as_str().into());
                (&None, None, None, to)
            }
        };
        let label = label.as_deref();
        if min.is_none() && max.is_none() {
            return self.builder.triple(label, to).map_err(text);
        }
        let part = self.builder.triple(None, to).map_err(text)?;
        let to = ek::TripleExpr::Repeat {
            part,
            min: u64::try_from(min.unwrap_or(1)).map_err(text)?,
            max: match max {
                Some(-1) => None,
                max => Some(u64::try_from(max.unwrap_or(1)).map_err(text)?),
            },
        };
        self.builder.triple(label, to).map_err(text)
    }
}

/// A bound by its shortest decimal form. The donor's syntax tree does not
/// keep the text.
fn bound(from: Option<donor::NumericLiteral>) -> Option<ek::Bound> {
    let (kind, lexical) = match from? {
        donor::NumericLiteral::Integer(value) => (ek::BoundKind::Integer, value.to_string()),
        donor::NumericLiteral::Fractional(value) => (ek::BoundKind::Decimal, value.to_string()),
    };
    let lexical = lexical.into();
    Some(ek::Bound { kind, lexical })
}

fn constraint(from: &donor::NodeConstraint) -> ek::NodeConstraint {
    let kind = from.node_kind.map(|kind| match kind {
        donor::NodeKind::Iri => ek::NodeKind::Iri,
        donor::NodeKind::BNode => ek::NodeKind::Blank,
        donor::NodeKind::NonLiteral => ek::NodeKind::NonLiteral,
        donor::NodeKind::Literal => ek::NodeKind::Literal,
    });
    ek::NodeConstraint {
        kind,
        datatype: from.datatype.as_deref().map(Into::into),
        length: from.length,
        min_length: from.minlength,
        max_length: from.maxlength,
        pattern: from.pattern.as_deref().map(|source| ek::PatternFacet {
            source: source.into(),
            flags: from.flags.as_deref().unwrap_or_default().into(),
        }),
        min_inclusive: bound(from.mininclusive),
        min_exclusive: bound(from.minexclusive),
        max_inclusive: bound(from.maxinclusive),
        max_exclusive: bound(from.maxexclusive),
        total_digits: from.totaldigits,
        fraction_digits: from.fractiondigits,
        values: from
            .values
            .as_ref()
            .map(|values| values.iter().map(member).collect()),
    }
}

fn stem(space: ek::Space, from: &donor::StemValue, except: Box<[ek::Exclusion]>) -> ek::Member {
    let stem = match from {
        donor::StemValue::Str(stem) => Some(stem.as_str().into()),
        donor::StemValue::Wildcard => None,
    };
    ek::Member::Stem {
        space,
        stem,
        except,
    }
}

fn plain(space: ek::Space, stem: &str) -> ek::Member {
    ek::Member::Stem {
        space,
        stem: Some(stem.into()),
        except: Box::default(),
    }
}

fn member(from: &donor::ValueSetValue) -> ek::Member {
    use donor::ValueSetValue as V;
    use ek::Exclusion::{Exact, Stem};
    match from {
        V::Iri(iri) => ek::Member::Iri(iri.as_str().into()),
        V::Literal(literal) => {
            let datatype = match (&literal.datatype, &literal.language) {
                (Some(datatype), _) => datatype.as_str(),
                (None, Some(_)) => LANG_STRING,
                (None, None) => XSD_STRING,
            };
            ek::Member::Literal {
                lexical: literal.value.as_str().into(),
                datatype: datatype.into(),
                language: literal.language.as_deref().map(Into::into),
                direction: None,
            }
        }
        V::Language { language_tag } => ek::Member::Language(language_tag.as_str().into()),
        V::IriStem { stem } => plain(ek::Space::Iri, stem),
        V::LiteralStem { stem } => plain(ek::Space::Literal, stem),
        V::LanguageStem { stem } => plain(ek::Space::Language, stem),
        V::IriStemRange {
            stem: from,
            exclusions,
        } => {
            let except = exclusions.iter().map(|exclusion| match exclusion {
                donor::IriExclusion::Iri(text) => Exact(text.as_str().into()),
                donor::IriExclusion::Stem(text) => Stem(text.as_str().into()),
            });
            stem(ek::Space::Iri, from, except.collect())
        }
        V::LiteralStemRange {
            stem: from,
            exclusions,
        } => {
            let except = exclusions.iter().map(|exclusion| match exclusion {
                donor::LiteralExclusion::Literal(text) => Exact(text.as_str().into()),
                donor::LiteralExclusion::Stem(text) => Stem(text.as_str().into()),
            });
            stem(ek::Space::Literal, from, except.collect())
        }
        V::LanguageStemRange {
            stem: from,
            exclusions,
        } => {
            let except = exclusions.iter().map(|exclusion| match exclusion {
                donor::LanguageExclusion::Language(text) => Exact(text.as_str().into()),
                donor::LanguageExclusion::Stem(text) => Stem(text.as_str().into()),
            });
            stem(ek::Space::Language, from, except.collect())
        }
    }
}

/// The triples of a graph, in the order of the donor.
pub(crate) fn rows(data: &RdfDataset) -> Vec<[TermValue; 3]> {
    data.quads_for_pattern(None, None, None, GraphMatch::Any)
        .map(|quad| [quad.s, quad.p, quad.o].map(|id| data.term_value(id)))
        .collect()
}

/// A term of the donor. The inputs hold no triple term and no direction.
pub(crate) fn term(from: &TermValue) -> Made<Term<'_>> {
    Ok(match from {
        TermValue::Iri(iri) => Term::Iri(iri),
        TermValue::Blank { label, .. } => Term::Blank(label),
        TermValue::Literal {
            lexical_form,
            datatype,
            language,
            direction: None,
        } => Term::Literal(Literal {
            lexical: lexical_form,
            datatype,
            language: language.as_deref(),
            direction: None,
        }),
        other => return Err(format!("no conversion of {other:?}")),
    })
}

pub(crate) fn triples(rows: &[[TermValue; 3]]) -> Made<Vec<Triple<'_>>> {
    let mut triples = Vec::with_capacity(rows.len());
    for [subject, predicate, object] in rows {
        let Term::Iri(predicate) = term(predicate)? else {
            return Err("a predicate that is no IRI".to_owned());
        };
        triples.push(Triple {
            subject: term(subject)?,
            predicate,
            object: term(object)?,
        });
    }
    Ok(triples)
}
