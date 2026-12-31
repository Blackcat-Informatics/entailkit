// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The syntax of a schema. Each expression is stored once and named by an id.
//! An expression is built after its parts, so the syntax has no cycle of its
//! own: recursion goes only through shape references and inclusions.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use entailkit_core::{Digest, Domain, KeySink, KeyWriter, Sha256};

use crate::node::{NodeConstraint, NodeKind};

/// The version of the canonical form of a schema.
const SCHEMA_VERSION: u8 = 1;

/// A declared shape of a schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShapeId(pub(crate) usize);

/// A shape expression of a schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExprId(pub(crate) usize);

/// A triple expression of a schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TripleId(pub(crate) usize);

/// A shape expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShapeExpr {
    /// Every part holds.
    And(Box<[ExprId]>),
    /// Some part holds.
    Or(Box<[ExprId]>),
    /// The part does not hold.
    Not(ExprId),
    /// The declared shape holds.
    Ref(ShapeId),
    /// The node itself satisfies the constraint.
    Node(NodeConstraint),
    /// The neighbourhood matches.
    Shape {
        /// The predicates whose unmatched triples are allowed.
        extra: Box<[Box<str>]>,
        /// The triple expression, if the shape has one.
        expression: Option<TripleId>,
    },
}

/// A triple expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TripleExpr {
    /// Every part matches.
    EachOf(Box<[TripleId]>),
    /// One part matches.
    OneOf(Box<[TripleId]>),
    /// One triple with the predicate.
    Constraint {
        /// Whether the triple points at the node in place of leaving it.
        inverse: bool,
        /// The predicate of the triple.
        predicate: Box<str>,
        /// What the node at the other end must satisfy.
        value: Option<ExprId>,
    },
    /// The part matches at least `min` and at most `max` times. No `max`
    /// means no upper bound.
    Repeat {
        /// The repeated triple expression.
        part: TripleId,
        /// The least number of matches.
        min: u64,
        /// The most matches.
        max: Option<u64>,
    },
    /// The triple expression with this label.
    Include(Box<str>),
}

/// A schema: declared shapes and the syntax that defines them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema {
    pub(crate) labels: Box<[Box<str>]>,
    pub(crate) definitions: Box<[Option<ExprId>]>,
    pub(crate) exprs: Box<[ShapeExpr]>,
    pub(crate) triples: Box<[(Option<Box<str>>, TripleExpr)]>,
}

impl Schema {
    /// A builder of a schema.
    #[must_use]
    pub const fn builder() -> Builder {
        Builder {
            labels: Vec::new(),
            ids: BTreeMap::new(),
            definitions: Vec::new(),
            exprs: Vec::new(),
            triples: Vec::new(),
        }
    }

    /// The label of a declared shape.
    #[must_use]
    pub fn label(&self, shape: ShapeId) -> Option<&str> {
        self.labels.get(shape.0).map(|label| &**label)
    }

    /// The SHA-256 digest of the schema's canonical form: the declarations,
    /// shape expressions and triple expressions, each in the order added.
    #[must_use]
    pub fn digest(&self) -> Digest {
        let mut key = KeyWriter::digesting(Domain::Schema, SCHEMA_VERSION);
        key.uint(self.labels.len() as u64);
        for (label, definition) in self.labels.iter().zip(&self.definitions) {
            key.text(label);
            optional(&mut key, definition.map(|id| id.0));
        }
        key.uint(self.exprs.len() as u64);
        for expr in &self.exprs {
            write_expr(&mut key, expr);
        }
        key.uint(self.triples.len() as u64);
        for (label, triple) in &self.triples {
            match label {
                Some(label) => key.uint(1).text(label),
                None => key.uint(0),
            };
            write_triple(&mut key, triple);
        }
        key.sum()
    }
}

fn optional(key: &mut KeyWriter<Sha256>, id: Option<usize>) {
    match id {
        Some(id) => key.uint(1).uint(id as u64),
        None => key.uint(0),
    };
}

fn list<S: KeySink>(key: &mut KeyWriter<S>, tag: u64, ids: impl ExactSizeIterator<Item = usize>) {
    key.uint(tag).uint(ids.len() as u64);
    for id in ids {
        key.uint(id as u64);
    }
}

fn write_expr(key: &mut KeyWriter<Sha256>, expr: &ShapeExpr) {
    match expr {
        ShapeExpr::And(parts) => list(key, 1, parts.iter().map(|id| id.0)),
        ShapeExpr::Or(parts) => list(key, 2, parts.iter().map(|id| id.0)),
        ShapeExpr::Not(part) => {
            key.uint(3).uint(part.0 as u64);
        }
        ShapeExpr::Ref(shape) => {
            key.uint(4).uint(shape.0 as u64);
        }
        ShapeExpr::Node(node) => write_node(key, node),
        ShapeExpr::Shape { extra, expression } => {
            key.uint(5).uint(extra.len() as u64);
            for predicate in extra {
                key.text(predicate);
            }
            optional(key, expression.map(|id| id.0));
        }
    }
}

fn write_node(key: &mut KeyWriter<Sha256>, node: &NodeConstraint) {
    key.uint(6).uint(match node.kind {
        None => 0,
        Some(NodeKind::Iri) => 1,
        Some(NodeKind::Blank) => 2,
        Some(NodeKind::NonLiteral) => 3,
        Some(NodeKind::Literal) => 4,
    });
    for facet in [node.length, node.min_length, node.max_length] {
        match facet {
            Some(value) => key.uint(1).uint(value),
            None => key.uint(0),
        };
    }
    match &node.pattern {
        Some(pattern) => key.uint(1).text(&pattern.source).text(&pattern.flags),
        None => key.uint(0),
    };
}

fn write_triple(key: &mut KeyWriter<Sha256>, triple: &TripleExpr) {
    match triple {
        TripleExpr::EachOf(parts) => list(key, 1, parts.iter().map(|id| id.0)),
        TripleExpr::OneOf(parts) => list(key, 2, parts.iter().map(|id| id.0)),
        TripleExpr::Constraint {
            inverse,
            predicate,
            value,
        } => {
            key.uint(3).uint(u64::from(*inverse)).text(predicate);
            optional(key, value.map(|id| id.0));
        }
        TripleExpr::Repeat { part, min, max } => {
            key.uint(5).uint(part.0 as u64).uint(*min);
            match max {
                Some(max) => key.uint(1).uint(*max),
                None => key.uint(0),
            };
        }
        TripleExpr::Include(label) => {
            key.uint(4).text(label);
        }
    }
}

/// Builds a [`Schema`] one declaration and one expression at a time.
#[derive(Debug, Default)]
pub struct Builder {
    labels: Vec<Box<str>>,
    ids: BTreeMap<Box<str>, ShapeId>,
    definitions: Vec<Option<ExprId>>,
    exprs: Vec<ShapeExpr>,
    triples: Vec<(Option<Box<str>>, TripleExpr)>,
}

impl Builder {
    /// Declares a shape with a label that no other shape has. A shape may be
    /// referred to before it is defined.
    ///
    /// # Errors
    ///
    /// Returns [`SchemaError::DuplicateLabel`] when a shape has the label.
    pub fn declare(&mut self, label: &str) -> Result<ShapeId, SchemaError> {
        if self.ids.contains_key(label) {
            return Err(SchemaError::DuplicateLabel(label.into()));
        }
        let id = ShapeId(self.labels.len());
        self.labels.push(label.into());
        self.definitions.push(None);
        self.ids.insert(label.into(), id);
        Ok(id)
    }

    /// Defines a declared shape by a shape expression.
    ///
    /// # Errors
    ///
    /// Returns an error for an id that this builder did not issue and for a
    /// shape that is already defined.
    pub fn define(&mut self, shape: ShapeId, expr: ExprId) -> Result<(), SchemaError> {
        self.known_expr(expr)?;
        match self.definitions.get_mut(shape.0) {
            None => Err(SchemaError::UnknownShape(shape)),
            Some(Some(_)) => Err(SchemaError::Redefined(shape)),
            Some(definition) => {
                *definition = Some(expr);
                Ok(())
            }
        }
    }

    /// Adds a shape expression whose parts this builder already holds.
    ///
    /// # Errors
    ///
    /// Returns an error for a part that this builder did not issue.
    pub fn expr(&mut self, expr: ShapeExpr) -> Result<ExprId, SchemaError> {
        match &expr {
            ShapeExpr::And(parts) | ShapeExpr::Or(parts) => {
                parts.iter().try_for_each(|&part| self.known_expr(part))?;
            }
            ShapeExpr::Not(part) => self.known_expr(*part)?,
            ShapeExpr::Node(_) => {}
            ShapeExpr::Ref(shape) => {
                if shape.0 >= self.labels.len() {
                    return Err(SchemaError::UnknownShape(*shape));
                }
            }
            ShapeExpr::Shape { expression, .. } => {
                expression
                    .iter()
                    .try_for_each(|&part| self.known_triple(part))?;
            }
        }
        let id = ExprId(self.exprs.len());
        self.exprs.push(expr);
        Ok(id)
    }

    /// Adds a triple expression, with the label under which inclusions name
    /// it, if it has one.
    ///
    /// # Errors
    ///
    /// Returns an error for a part that this builder did not issue.
    pub fn triple(
        &mut self,
        label: Option<&str>,
        triple: TripleExpr,
    ) -> Result<TripleId, SchemaError> {
        match &triple {
            TripleExpr::EachOf(parts) | TripleExpr::OneOf(parts) => {
                parts.iter().try_for_each(|&part| self.known_triple(part))?;
            }
            TripleExpr::Constraint { value, .. } => {
                value.iter().try_for_each(|&part| self.known_expr(part))?;
            }
            TripleExpr::Repeat { part, min, max } => {
                self.known_triple(*part)?;
                if max.is_some_and(|max| max < *min) {
                    return Err(SchemaError::EmptyRepeat);
                }
            }
            TripleExpr::Include(_) => {}
        }
        let id = TripleId(self.triples.len());
        self.triples.push((label.map(Into::into), triple));
        Ok(id)
    }

    /// The schema built so far.
    #[must_use]
    pub fn finish(self) -> Schema {
        Schema {
            labels: self.labels.into_iter().collect(),
            definitions: self.definitions.into_iter().collect(),
            exprs: self.exprs.into_iter().collect(),
            triples: self.triples.into_iter().collect(),
        }
    }

    fn known_expr(&self, expr: ExprId) -> Result<(), SchemaError> {
        if expr.0 < self.exprs.len() {
            Ok(())
        } else {
            Err(SchemaError::UnknownExpression(expr))
        }
    }

    fn known_triple(&self, triple: TripleId) -> Result<(), SchemaError> {
        if triple.0 < self.triples.len() {
            Ok(())
        } else {
            Err(SchemaError::UnknownTriple(triple))
        }
    }
}

/// A rejected schema construction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaError {
    /// A shape with this label already exists.
    DuplicateLabel(Box<str>),
    /// The shape already has a definition.
    Redefined(ShapeId),
    /// The builder holds no shape with this id.
    UnknownShape(ShapeId),
    /// The builder holds no shape expression with this id.
    UnknownExpression(ExprId),
    /// A repetition allows fewer matches than it requires.
    EmptyRepeat,
    /// The builder holds no triple expression with this id.
    UnknownTriple(TripleId),
}
