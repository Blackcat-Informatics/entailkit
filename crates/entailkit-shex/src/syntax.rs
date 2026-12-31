// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The syntax of a schema. Each expression is stored once and named by an id.
//! An expression is built after its parts, so the syntax has no cycle of its
//! own: recursion goes only through shape references and inclusions.

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::vec::Vec;
use core::convert::Infallible;

use entailkit_core::{Digest, Domain, KeySink, KeyWriter, Sha256, bytes_of};

use crate::node::{Bound, NodeConstraint, write_node};

/// The version of the canonical form of a schema.
const SCHEMA_VERSION: u8 = 1;

/// A declared shape of a schema.
///
/// An id is an index into the declarations of one builder. A builder checks
/// only that an id is in range, so an id that another builder issued is
/// accepted when its index is in range. Pass only the ids that a builder issued.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ShapeId(pub(crate) usize);

/// A shape expression of a schema.
///
/// An id is an index into the declarations of one builder. A builder checks
/// only that an id is in range, so an id that another builder issued is
/// accepted when its index is in range. Pass only the ids that a builder issued.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ExprId(pub(crate) usize);

/// A triple expression of a schema.
///
/// An id is an index into the declarations of one builder. A builder checks
/// only that an id is in range, so an id that another builder issued is
/// accepted when its index is in range. Pass only the ids that a builder issued.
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
    Shape(Shape),
}

/// What a neighbourhood must match.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shape {
    /// Whether each triple that leaves the node needs a predicate that the
    /// triple expression names.
    pub closed: bool,
    /// The predicates whose unmatched triples are allowed.
    pub extra: Box<[Box<str>]>,
    /// The triple expression, if the shape has one.
    pub expression: Option<TripleId>,
    /// What runs after the triple expression matches and its actions succeed.
    pub actions: Box<[Action]>,
}

/// A semantic action: a name and the code that the host reads under it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// The identifier of the extension.
    pub name: Box<str>,
    /// The code, if the action has any.
    pub code: Option<Box<str>>,
}

/// How a declared shape is defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Definition {
    Missing,
    External,
    Expr(ExprId),
}

/// An expression of either kind, in the order added.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Part {
    Expr(ExprId),
    Triple(TripleId),
}

/// A triple expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TripleExpr {
    /// Every part matches.
    EachOf {
        /// The parts, in order.
        parts: Box<[TripleId]>,
        /// What runs when a triple took part in the match.
        actions: Box<[Action]>,
    },
    /// One part matches.
    OneOf {
        /// The parts, in order.
        parts: Box<[TripleId]>,
        /// What runs when a triple took part in the match.
        actions: Box<[Action]>,
    },
    /// One triple with the predicate.
    Constraint {
        /// Whether the triple points at the node in place of leaving it.
        inverse: bool,
        /// The predicate of the triple.
        predicate: Box<str>,
        /// What the node at the other end must satisfy.
        value: Option<ExprId>,
        /// What runs for each triple that the constraint matches.
        actions: Box<[Action]>,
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

impl TripleExpr {
    /// The triple expressions that this one is made of. An inclusion has
    /// none, because it names its target by label.
    pub(crate) const fn parts(&self) -> &[TripleId] {
        match self {
            Self::EachOf { parts, .. } | Self::OneOf { parts, .. } => parts,
            Self::Repeat { part, .. } => core::slice::from_ref(part),
            Self::Constraint { .. } | Self::Include(_) => &[],
        }
    }

    /// The actions that this expression runs.
    pub(crate) const fn actions(&self) -> &[Action] {
        match self {
            Self::EachOf { actions, .. }
            | Self::OneOf { actions, .. }
            | Self::Constraint { actions, .. } => actions,
            Self::Repeat { .. } | Self::Include(_) => &[],
        }
    }
}

/// A schema: declared shapes and the syntax that defines them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema {
    pub(crate) imports: Box<[Box<str>]>,
    pub(crate) start: Option<ExprId>,
    pub(crate) start_actions: Box<[Action]>,
    pub(crate) labels: Box<[Box<str>]>,
    pub(crate) definitions: Box<[Definition]>,
    pub(crate) exprs: Box<[ShapeExpr]>,
    pub(crate) triples: Box<[Labelled]>,
    pub(crate) order: Box<[Part]>,
}

impl Schema {
    /// A builder of a schema.
    #[must_use]
    pub fn builder() -> Builder {
        Builder::default()
    }

    /// The label of a declared shape.
    #[must_use]
    pub fn label(&self, shape: ShapeId) -> Option<&str> {
        self.labels.get(shape.0).map(|label| &**label)
    }

    /// The shape expressions and triple expressions that the schema holds.
    /// A shared expression counts once.
    #[must_use]
    pub fn size(&self) -> usize {
        self.order.len()
    }

    /// The SHA-256 digest of the schema's canonical form: the imports, the
    /// start, the declarations, the shape expressions and the triple
    /// expressions, each in the order added.
    ///
    /// The walk is not charged to any account. Admission walks the same form
    /// with its account, and [`Request::key`](crate::Request::key) states it.
    #[must_use]
    pub fn digest(&self) -> Digest {
        match self.digest_with::<Infallible>(&mut || Ok(())) {
            Ok(digest) => digest,
            Err(never) => match never {},
        }
    }

    /// The digest of the canonical form. `step` is called once for each
    /// element that the walk visits, and a failure of `step` ends the walk.
    pub(crate) fn digest_with<E>(
        &self,
        step: &mut dyn FnMut() -> Result<(), E>,
    ) -> Result<Digest, E> {
        let mut key = KeyWriter::digesting(Domain::Schema, SCHEMA_VERSION);
        key.uint(self.imports.len() as u64);
        for import in &self.imports {
            step()?;
            key.text(import);
        }
        optional(&mut key, self.start.map(|id| id.0));
        write_actions(&mut key, &self.start_actions, step)?;
        key.uint(self.labels.len() as u64);
        for (label, definition) in self.labels.iter().zip(&self.definitions) {
            step()?;
            key.text(label);
            match definition {
                Definition::Missing => key.uint(0),
                Definition::External => key.uint(1),
                Definition::Expr(id) => key.uint(2).uint(id.0 as u64),
            };
        }
        key.uint(self.exprs.len() as u64);
        for expr in &self.exprs {
            step()?;
            write_expr(&mut key, expr, step)?;
        }
        key.uint(self.triples.len() as u64);
        for (label, triple) in &self.triples {
            step()?;
            text(&mut key, label.as_deref());
            write_triple(&mut key, triple, step)?;
        }
        Ok(key.sum())
    }

    /// Calls `visit` with each direct part of an expression.
    pub(crate) fn parts(&self, part: Part, visit: impl FnMut(Part)) {
        parts_of(&self.exprs, &self.triples, part, visit);
    }
}

type Labelled = (Option<Box<str>>, TripleExpr);

/// Calls `visit` with each direct part of an expression among some.
fn parts_of(exprs: &[ShapeExpr], triples: &[Labelled], part: Part, mut visit: impl FnMut(Part)) {
    match part {
        Part::Expr(id) => match exprs.get(id.0) {
            Some(ShapeExpr::And(parts) | ShapeExpr::Or(parts)) => {
                parts.iter().for_each(|&part| visit(Part::Expr(part)));
            }
            Some(&ShapeExpr::Not(part)) => visit(Part::Expr(part)),
            Some(ShapeExpr::Shape(shape)) => {
                let parts = shape.expression.iter();
                parts.for_each(|&part| visit(Part::Triple(part)));
            }
            Some(ShapeExpr::Ref(_) | ShapeExpr::Node(_)) | None => {}
        },
        Part::Triple(id) => match triples.get(id.0).map(|(_, triple)| triple) {
            Some(&TripleExpr::Constraint { value, .. }) => {
                let parts = value.iter();
                parts.for_each(|&value| visit(Part::Expr(value)));
            }
            Some(triple) => {
                let parts = triple.parts().iter();
                parts.for_each(|&part| visit(Part::Triple(part)));
            }
            None => {}
        },
    }
}

/// The bytes that some actions request.
pub(crate) fn actions_memory(actions: &[Action]) -> u64 {
    actions.iter().fold(0, |sum, action| {
        let code = action.code.as_ref().map_or(0, |code| code.len());
        let text = bytes_of::<u8>(action.name.len() + code);
        sum.saturating_add(bytes_of::<Action>(1))
            .saturating_add(text)
    })
}

impl Shape {
    /// The bytes that the lists of the shape request.
    pub(crate) fn memory(&self) -> u64 {
        let extra = self.extra.iter().fold(0, |sum, predicate| {
            bytes_of::<Box<str>>(1)
                .saturating_add(predicate.len() as u64)
                .saturating_add(sum)
        });
        extra.saturating_add(actions_memory(&self.actions))
    }
}

fn optional(key: &mut KeyWriter<Sha256>, id: Option<usize>) {
    match id {
        Some(id) => key.uint(1).uint(id as u64),
        None => key.uint(0),
    };
}

/// Writes a text that may be absent.
pub(crate) fn text(key: &mut KeyWriter<Sha256>, value: Option<&str>) {
    match value {
        Some(value) => key.uint(1).text(value),
        None => key.uint(0),
    };
}

fn list<S: KeySink, E>(
    key: &mut KeyWriter<S>,
    tag: u64,
    ids: impl ExactSizeIterator<Item = usize>,
    step: &mut dyn FnMut() -> Result<(), E>,
) -> Result<(), E> {
    key.uint(tag).uint(ids.len() as u64);
    for id in ids {
        step()?;
        key.uint(id as u64);
    }
    Ok(())
}

fn write_actions<E>(
    key: &mut KeyWriter<Sha256>,
    actions: &[Action],
    step: &mut dyn FnMut() -> Result<(), E>,
) -> Result<(), E> {
    key.uint(actions.len() as u64);
    for action in actions {
        step()?;
        key.text(&action.name);
        text(key, action.code.as_deref());
    }
    Ok(())
}

fn write_expr<E>(
    key: &mut KeyWriter<Sha256>,
    expr: &ShapeExpr,
    step: &mut dyn FnMut() -> Result<(), E>,
) -> Result<(), E> {
    match expr {
        ShapeExpr::And(parts) => list(key, 1, parts.iter().map(|id| id.0), step),
        ShapeExpr::Or(parts) => list(key, 2, parts.iter().map(|id| id.0), step),
        ShapeExpr::Not(part) => {
            key.uint(3).uint(part.0 as u64);
            Ok(())
        }
        ShapeExpr::Ref(shape) => {
            key.uint(4).uint(shape.0 as u64);
            Ok(())
        }
        ShapeExpr::Shape(shape) => {
            key.uint(5).uint(u64::from(shape.closed));
            key.uint(shape.extra.len() as u64);
            for predicate in &shape.extra {
                step()?;
                key.text(predicate);
            }
            optional(key, shape.expression.map(|id| id.0));
            write_actions(key, &shape.actions, step)
        }
        ShapeExpr::Node(node) => {
            key.uint(6);
            write_node(key, node, step)
        }
    }
}

fn write_triple<E>(
    key: &mut KeyWriter<Sha256>,
    triple: &TripleExpr,
    step: &mut dyn FnMut() -> Result<(), E>,
) -> Result<(), E> {
    match triple {
        TripleExpr::EachOf { parts, .. } => list(key, 1, parts.iter().map(|id| id.0), step)?,
        TripleExpr::OneOf { parts, .. } => list(key, 2, parts.iter().map(|id| id.0), step)?,
        TripleExpr::Constraint {
            inverse,
            predicate,
            value,
            ..
        } => {
            key.uint(3).uint(u64::from(*inverse)).text(predicate);
            optional(key, value.map(|id| id.0));
        }
        TripleExpr::Include(label) => {
            key.uint(4).text(label);
        }
        TripleExpr::Repeat { part, min, max } => {
            key.uint(5).uint(part.0 as u64).uint(*min);
            match max {
                Some(max) => key.uint(1).uint(*max),
                None => key.uint(0),
            };
        }
    }
    write_actions(key, triple.actions(), step)
}

/// Builds a [`Schema`] one declaration and one expression at a time.
#[derive(Debug, Default)]
pub struct Builder {
    imports: Vec<Box<str>>,
    start: Option<ExprId>,
    start_actions: Vec<Action>,
    labels: Vec<Box<str>>,
    ids: BTreeMap<Box<str>, ShapeId>,
    definitions: Vec<Definition>,
    exprs: Vec<ShapeExpr>,
    triples: Vec<Labelled>,
    order: Vec<Part>,
}

impl Builder {
    /// Names a schema whose declared shapes this one takes in. Its start and
    /// its start actions are not taken in.
    pub fn import(&mut self, name: &str) {
        self.imports.push(name.into());
    }

    /// States the shape expression that a request selects without a label.
    ///
    /// # Errors
    ///
    /// Returns an error for an id that is out of range for this builder and for a
    /// second start.
    pub fn start(&mut self, expr: ExprId) -> Result<(), SchemaError> {
        self.known_expr(expr)?;
        if self.start.is_some() {
            return Err(SchemaError::SecondStart);
        }
        self.start = Some(expr);
        Ok(())
    }

    /// Adds an action that runs once in each validation, before any node is
    /// checked.
    pub fn start_action(&mut self, action: Action) {
        self.start_actions.push(action);
    }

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
        Ok(self.shape(label))
    }

    /// The shape with a label, declared now if none has it.
    pub(crate) fn shape(&mut self, label: &str) -> ShapeId {
        if let Some(&id) = self.ids.get(label) {
            return id;
        }
        let id = ShapeId(self.labels.len());
        self.labels.push(label.into());
        self.definitions.push(Definition::Missing);
        self.ids.insert(label.into(), id);
        id
    }

    /// Defines a declared shape by a shape expression.
    ///
    /// # Errors
    ///
    /// Returns an error for an id that is out of range for this builder and for a
    /// shape that is already defined.
    pub fn define(&mut self, shape: ShapeId, expr: ExprId) -> Result<(), SchemaError> {
        self.known_expr(expr)?;
        self.settle(shape, Definition::Expr(expr))
    }

    /// States that a declared shape is defined outside the schema. Admission
    /// asks its [`Resolver`](crate::Resolver) for the definition.
    ///
    /// # Errors
    ///
    /// Returns an error for an id that is out of range for this builder and for a
    /// shape that is already defined.
    pub fn define_external(&mut self, shape: ShapeId) -> Result<(), SchemaError> {
        self.settle(shape, Definition::External)
    }

    fn settle(&mut self, shape: ShapeId, by: Definition) -> Result<(), SchemaError> {
        match self.definitions.get_mut(shape.0) {
            None => Err(SchemaError::UnknownShape(shape)),
            Some(definition @ Definition::Missing) => {
                *definition = by;
                Ok(())
            }
            Some(_) => Err(SchemaError::Redefined(shape)),
        }
    }

    /// Takes over the start of the schema that takes in others.
    pub(crate) fn head(&mut self, start: Option<ExprId>, actions: &[Action]) {
        self.start = start;
        self.start_actions = actions.into();
    }

    /// The label of a shape that this builder issued.
    pub(crate) fn label(&self, shape: ShapeId) -> Box<str> {
        self.labels.get(shape.0).cloned().unwrap_or_default()
    }

    /// Calls `visit` with each direct part of an expression.
    pub(crate) fn parts(&self, part: Part, visit: impl FnMut(Part)) {
        parts_of(&self.exprs, &self.triples, part, visit);
    }

    /// Whether an expression held and one of another schema say the same,
    /// apart from what their parts say.
    pub(crate) fn alike(&self, held: Part, from: &Schema, by: Part) -> bool {
        match (held, by) {
            (Part::Expr(held), Part::Expr(by)) => {
                match (self.exprs.get(held.0), from.exprs.get(by.0)) {
                    (Some(ShapeExpr::And(_)), Some(ShapeExpr::And(_)))
                    | (Some(ShapeExpr::Or(_)), Some(ShapeExpr::Or(_)))
                    | (Some(ShapeExpr::Not(_)), Some(ShapeExpr::Not(_))) => true,
                    (Some(ShapeExpr::Ref(held)), Some(ShapeExpr::Ref(by))) => {
                        self.labels.get(held.0) == from.labels.get(by.0)
                    }
                    (Some(ShapeExpr::Node(held)), Some(ShapeExpr::Node(by))) => held == by,
                    (Some(ShapeExpr::Shape(held)), Some(ShapeExpr::Shape(by))) => {
                        held.closed == by.closed
                            && held.extra == by.extra
                            && held.actions == by.actions
                    }
                    _ => false,
                }
            }
            (Part::Triple(held), Part::Triple(by)) => {
                let (Some((name, held)), Some((other, by))) =
                    (self.triples.get(held.0), from.triples.get(by.0))
                else {
                    return false;
                };
                let same = match (held, by) {
                    (TripleExpr::EachOf { .. }, TripleExpr::EachOf { .. })
                    | (TripleExpr::OneOf { .. }, TripleExpr::OneOf { .. }) => true,
                    (
                        TripleExpr::Constraint {
                            inverse, predicate, ..
                        },
                        TripleExpr::Constraint {
                            inverse: turned,
                            predicate: named,
                            ..
                        },
                    ) => inverse == turned && predicate == named,
                    (
                        TripleExpr::Repeat { min, max, .. },
                        TripleExpr::Repeat {
                            min: least,
                            max: most,
                            ..
                        },
                    ) => min == least && max == most,
                    (TripleExpr::Include(held), TripleExpr::Include(by)) => held == by,
                    _ => false,
                };
                same && name == other && held.actions() == by.actions()
            }
            _ => false,
        }
    }

    /// The definition of a shape, for a schema that takes in others.
    pub(crate) fn definition(&mut self, shape: ShapeId) -> Option<&mut Definition> {
        self.definitions.get_mut(shape.0)
    }

    /// Adds a shape expression whose parts this builder already holds.
    ///
    /// # Errors
    ///
    /// Returns an error for a part whose id is out of range for this builder and for a
    /// numeric bound that is not a number of its kind.
    pub fn expr(&mut self, expr: ShapeExpr) -> Result<ExprId, SchemaError> {
        match &expr {
            ShapeExpr::And(parts) | ShapeExpr::Or(parts) => {
                parts.iter().try_for_each(|&part| self.known_expr(part))?;
            }
            ShapeExpr::Not(part) => self.known_expr(*part)?,
            ShapeExpr::Node(node) => {
                if let Some(bound) = node.bounds().find(|bound| bound.number().is_none()) {
                    return Err(SchemaError::InvalidBound(bound.clone()));
                }
            }
            ShapeExpr::Ref(shape) => {
                if shape.0 >= self.labels.len() {
                    return Err(SchemaError::UnknownShape(*shape));
                }
            }
            ShapeExpr::Shape(shape) => {
                let mut parts = shape.expression.iter();
                parts.try_for_each(|&part| self.known_triple(part))?;
            }
        }
        Ok(self.push_expr(expr))
    }

    /// Adds a shape expression whose parts are known to be held.
    pub(crate) fn push_expr(&mut self, expr: ShapeExpr) -> ExprId {
        let id = ExprId(self.exprs.len());
        self.exprs.push(expr);
        self.order.push(Part::Expr(id));
        id
    }

    /// Adds a triple expression, with the label under which inclusions name
    /// it, if it has one.
    ///
    /// # Errors
    ///
    /// Returns an error for a part whose id is out of range for this builder and for a
    /// repetition whose least number exceeds its most.
    pub fn triple(
        &mut self,
        label: Option<&str>,
        triple: TripleExpr,
    ) -> Result<TripleId, SchemaError> {
        let mut parts = triple.parts().iter();
        parts.try_for_each(|&part| self.known_triple(part))?;
        match &triple {
            TripleExpr::Constraint { value, .. } => {
                value.iter().try_for_each(|&part| self.known_expr(part))?;
            }
            TripleExpr::Repeat { min, max, .. } if max.is_some_and(|max| max < *min) => {
                return Err(SchemaError::EmptyRepeat);
            }
            _ => {}
        }
        Ok(self.push_triple(label, triple))
    }

    /// Adds a triple expression whose parts are known to be held.
    pub(crate) fn push_triple(&mut self, label: Option<&str>, triple: TripleExpr) -> TripleId {
        let id = TripleId(self.triples.len());
        self.triples.push((label.map(Into::into), triple));
        self.order.push(Part::Triple(id));
        id
    }

    /// The schema built so far.
    #[must_use]
    pub fn finish(self) -> Schema {
        Schema {
            imports: self.imports.into(),
            start: self.start,
            start_actions: self.start_actions.into(),
            labels: self.labels.into(),
            definitions: self.definitions.into(),
            exprs: self.exprs.into(),
            triples: self.triples.into(),
            order: self.order.into(),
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
    /// The schema already has a start.
    SecondStart,
    /// The bound is not a number of its kind.
    InvalidBound(Bound),
    /// A repetition allows fewer matches than it requires.
    EmptyRepeat,
    /// The builder holds no triple expression with this id.
    UnknownTriple(TripleId),
}
