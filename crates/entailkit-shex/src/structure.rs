// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The structural requirements of a schema and the dependencies between its
//! shapes.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{Components, bytes_of, components, components_bytes, map_bytes};

use crate::Refusal;
use crate::syntax::{Definition, ExprId, Schema, ShapeExpr, ShapeId, TripleExpr, TripleId};
use crate::work::Work;

/// That one shape's definition refers to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Dependency {
    /// The declaring shape.
    pub from: ShapeId,
    /// The shape referred to.
    pub to: ShapeId,
    /// Whether the reference is under an odd number of negations, or under a
    /// forward constraint on an `EXTRA` predicate.
    pub negated: bool,
    /// Whether the reference crosses no triple constraint.
    pub reference_only: bool,
}

/// A structural requirement that a schema breaks, named by its label.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum StructureError {
    /// A shape is declared and never defined.
    UndefinedShape(Box<str>),
    /// An inclusion names no triple expression.
    UndefinedInclusion(Box<str>),
    /// Two triple expressions have the label.
    DuplicateTripleLabel(Box<str>),
    /// A shape and a triple expression have the label.
    LabelCollision(Box<str>),
    /// The shape refers to itself across no triple constraint.
    ReferenceCycle(Box<str>),
    /// A negated reference to the shape lies on a dependency cycle.
    NegatedCycle(Box<str>),
    /// The inclusion of the triple expression leads back to itself.
    InclusionCycle(Box<str>),
    /// A cycle of nested shapes crosses the inclusion of the triple expression
    /// and holds a negated or `EXTRA`-forced constraint. Its result is not
    /// fixed by the greatest fixed point of a monotone reading.
    NegatedInclusionCycle(Box<str>),
}

pub(crate) struct Analysis {
    pub(crate) dependencies: Vec<Dependency>,
    pub(crate) order: Vec<ShapeId>,
    pub(crate) recursive: Vec<bool>,
    /// Whether each shape expression lies on a cycle of nested shapes. The
    /// check of such an expression at a node is kept as a state, as the check
    /// of a declared shape is.
    pub(crate) cyclic: Vec<bool>,
    /// The triple expression that each inclusion names.
    targets: Vec<Option<TripleId>>,
    /// The triple expressions, each after those it is made of or includes.
    pub(crate) expansion: Vec<usize>,
}

impl Analysis {
    /// The triple expression that an inclusion names, or `None` for any
    /// other expression.
    pub(crate) fn target(&self, inclusion: usize) -> Option<TripleId> {
        self.targets.get(inclusion).copied().flatten()
    }
}

/// The place of an expression in the walk.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Context {
    /// The shape expression whose triple expression holds the expression. It
    /// is `None` only at the root of a walk.
    owner: Option<ExprId>,
    /// The parity of the `NOT`s above the expression in the whole walk. A
    /// reference under an odd number is negated.
    negated: bool,
    /// The parity of the `NOT`s above the expression within its owner. A
    /// nesting under an odd number is negated.
    local: bool,
    /// Whether a constraint whose predicate is `EXTRA` lies above the
    /// expression. Such a reference is negated whatever the parity.
    forced: bool,
    /// The inclusion through which the owner reaches the expression, if any.
    via: Option<TripleId>,
}

impl Context {
    /// The context of the expression that a walk starts with.
    const ROOT: Self = Self {
        owner: None,
        negated: false,
        local: false,
        forced: false,
        via: None,
    };
}

/// An expression still to be read, with the context that reaches it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Frame {
    /// A shape expression. `reference_only` holds while no triple constraint
    /// lies above it.
    Shape {
        expr: ExprId,
        context: Context,
        reference_only: bool,
    },
    /// A triple expression under the shape expression that owns it.
    Triple { triple: TripleId, context: Context },
}

/// A shape expression that a constraint of another shape expression takes as
/// its value, directly or under `AND`, `OR` and `NOT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Nesting {
    /// The shape expression whose constraint it is.
    from: ExprId,
    /// The shape expression nested in it.
    to: ExprId,
    /// Whether the nesting is under an odd number of negations within `from`,
    /// or under a forced constraint.
    negated: bool,
    /// The inclusion through which `from` reaches the constraint, if any.
    via: Option<TripleId>,
}

pub(crate) fn analyze(schema: &Schema, work: &mut Work<'_>) -> Result<Analysis, Refusal> {
    let mut errors = BTreeSet::new();
    let labels = triple_labels(schema, work, &mut errors)?;
    let mut dependencies = BTreeSet::new();
    let mut nestings = BTreeSet::new();
    for (from, (definition, label)) in schema.definitions.iter().zip(&schema.labels).enumerate() {
        work.step()?;
        let Definition::Expr(definition) = *definition else {
            errors.insert(StructureError::UndefinedShape(label.clone()));
            continue;
        };
        let from = ShapeId(from);
        let mark = work.nested();
        let mut walk = Walk {
            schema,
            labels: &labels,
            seen: BTreeSet::new(),
            pending: Vec::new(),
        };
        walk.visit(
            Frame::Shape {
                expr: definition,
                context: Context::ROOT,
                reference_only: true,
            },
            work,
        )?;
        while let Some(frame) = walk.pending.pop() {
            walk.read(
                frame,
                from,
                work,
                &mut dependencies,
                &mut nestings,
                &mut errors,
            )?;
        }
        work.rewind_nested(mark);
    }
    let (targets, expansion) = inclusions(schema, &labels, work, &mut errors)?;

    work.hold(bytes_of::<Dependency>(dependencies.len()))?;
    let dependencies: Vec<Dependency> = dependencies.into_iter().collect();
    let shapes = schema.labels.len();
    let all = parts(shapes, &dependencies, |_| true, work)?;
    let unguarded = parts(shapes, &dependencies, |edge| edge.reference_only, work)?;
    work.hold(bytes_of::<bool>(shapes).saturating_add(bytes_of::<ShapeId>(shapes)))?;
    let mut recursive = alloc::vec![false; shapes];
    for edge in &dependencies {
        work.step()?;
        let name = |shape: ShapeId| schema.labels.get(shape.0).cloned();
        if same_part(&all, edge.from.0, edge.to.0) {
            if let Some(slot) = recursive.get_mut(edge.from.0) {
                *slot = true;
            }
            if edge.negated {
                errors.extend(name(edge.to).map(StructureError::NegatedCycle));
            }
        }
        if edge.reference_only && same_part(&unguarded, edge.from.0, edge.to.0) {
            errors.extend(name(edge.from).map(StructureError::ReferenceCycle));
        }
    }
    let nestings: Vec<Nesting> = nestings.into_iter().collect();
    let cyclic = nested_cycles(schema, &nestings, work, &mut errors)?;
    if !errors.is_empty() {
        return Err(Refusal::Structure(errors.into_iter().collect()));
    }
    let order = all
        .members
        .iter()
        .flatten()
        .map(|&node| ShapeId(node))
        .collect();
    Ok(Analysis {
        dependencies,
        order,
        recursive,
        cyclic,
        targets,
        expansion,
    })
}

/// Marks the shape expressions on a cycle of nestings, and refuses a negated
/// or forced nesting on a cycle that crosses an inclusion.
fn nested_cycles(
    schema: &Schema,
    nestings: &[Nesting],
    work: &mut Work<'_>,
    errors: &mut BTreeSet<StructureError>,
) -> Result<Vec<bool>, Refusal> {
    let exprs = schema.exprs.len();
    let nested = nested_parts(exprs, nestings, work)?;
    work.hold(bytes_of::<bool>(exprs))?;
    let mut cyclic = alloc::vec![false; exprs];
    for edge in nestings {
        work.step()?;
        if !same_part(&nested, edge.from.0, edge.to.0) {
            continue;
        }
        for expr in [edge.from, edge.to] {
            if let Some(slot) = cyclic.get_mut(expr.0) {
                *slot = true;
            }
        }
        // An expression and a triple expression are built from earlier ones,
        // so a cycle of nestings always crosses an inclusion.
        if let Some(label) = inclusion_label(schema, edge.via).filter(|_| edge.negated) {
            errors.insert(StructureError::NegatedInclusionCycle(label));
        }
    }
    Ok(cyclic)
}

/// The label of the triple expression that an inclusion reaches.
fn inclusion_label(schema: &Schema, via: Option<TripleId>) -> Option<Box<str>> {
    schema.triples.get(via?.0)?.0.clone()
}

/// The target of each inclusion, and the triple expressions in an order that
/// puts each after those it is made of or includes.
fn inclusions(
    schema: &Schema,
    labels: &BTreeMap<&str, TripleId>,
    work: &mut Work<'_>,
    errors: &mut BTreeSet<StructureError>,
) -> Result<(Vec<Option<TripleId>>, Vec<usize>), Refusal> {
    let triples = schema.triples.len();
    work.hold(bytes_of::<(Option<TripleId>, usize)>(triples))?;
    for bytes in components_bytes(triples) {
        work.hold(bytes)?;
    }
    let mut targets = Vec::with_capacity(triples);
    for (_, triple) in &schema.triples {
        work.step()?;
        let TripleExpr::Include(label) = triple else {
            targets.push(None);
            continue;
        };
        let target = labels.get(&**label).copied();
        if target.is_none() {
            errors.insert(StructureError::UndefinedInclusion(label.clone()));
        }
        targets.push(target);
    }
    let next = |triple: usize, place: usize| {
        let target = targets.get(triple).copied().flatten();
        let target = target.filter(|_| place == 0);
        let part = || {
            let (_, triple) = schema.triples.get(triple)?;
            triple.parts().get(place).copied()
        };
        target.or_else(part).map(|triple| triple.0)
    };
    let found = components(triples, next, || work.step())?;
    // Parts are older than their wholes, so every cycle has an inclusion.
    for (at, target) in targets.iter().enumerate() {
        if let Some(target) = target
            && found.part.get(at) == found.part.get(target.0)
            && let Some((_, TripleExpr::Include(label))) = schema.triples.get(at)
        {
            errors.insert(StructureError::InclusionCycle(label.clone()));
        }
    }
    let expansion = found.members.into_iter().flatten().collect();
    Ok((targets, expansion))
}

/// Whether both ends of a dependency lie in one strongly connected part, so
/// that the dependency lies on a cycle.
fn same_part(found: &Components, from: usize, to: usize) -> bool {
    found.part.get(from) == found.part.get(to)
}

/// The strongly connected parts of the dependencies that `counted` admits.
/// `dependencies` is sorted by its declaring shape.
fn parts(
    shapes: usize,
    dependencies: &[Dependency],
    counted: impl Fn(&Dependency) -> bool,
    work: &mut Work<'_>,
) -> Result<Components, Refusal> {
    for bytes in components_bytes(shapes) {
        work.hold(bytes)?;
    }
    let listed = entailkit_core::lists_bytes::<usize>(shapes, dependencies.len());
    work.hold(listed.saturating_add(bytes_of::<Vec<usize>>(shapes)))?;
    let mut targets: Vec<Vec<usize>> = alloc::vec![Vec::new(); shapes];
    for edge in dependencies.iter().filter(|edge| counted(edge)) {
        work.step()?;
        if let Some(list) = targets.get_mut(edge.from.0) {
            list.push(edge.to.0);
        }
    }
    let next = |node: usize, place: usize| targets.get(node)?.get(place).copied();
    Ok(components(shapes, next, || work.step())?)
}

/// The strongly connected parts of the nestings between shape expressions.
fn nested_parts(
    exprs: usize,
    nestings: &[Nesting],
    work: &mut Work<'_>,
) -> Result<Components, Refusal> {
    for bytes in components_bytes(exprs) {
        work.hold(bytes)?;
    }
    let listed = entailkit_core::lists_bytes::<usize>(exprs, nestings.len());
    work.hold(listed.saturating_add(bytes_of::<Vec<usize>>(exprs)))?;
    let mut targets: Vec<Vec<usize>> = alloc::vec![Vec::new(); exprs];
    for edge in nestings {
        work.step()?;
        if let Some(list) = targets.get_mut(edge.from.0) {
            list.push(edge.to.0);
        }
    }
    let next = |node: usize, place: usize| targets.get(node)?.get(place).copied();
    Ok(components(exprs, next, || work.step())?)
}

/// The triple expression of each label.
fn triple_labels<'a>(
    schema: &'a Schema,
    work: &mut Work<'_>,
    errors: &mut BTreeSet<StructureError>,
) -> Result<BTreeMap<&'a str, TripleId>, Refusal> {
    let named = map_bytes::<&str>(schema.labels.len());
    work.hold(named.saturating_add(map_bytes::<(&str, TripleId)>(schema.triples.len())))?;
    let shapes: BTreeSet<&str> = schema.labels.iter().map(|label| &**label).collect();
    let mut labels = BTreeMap::new();
    for (position, (label, _)) in schema.triples.iter().enumerate() {
        work.step()?;
        let Some(label) = label else { continue };
        let id = TripleId(position);
        if labels.insert(&**label, id).is_some() {
            errors.insert(StructureError::DuplicateTripleLabel(label.clone()));
        }
        if shapes.contains(&**label) {
            errors.insert(StructureError::LabelCollision(label.clone()));
        }
    }
    Ok(labels)
}

/// The reading of one declared shape.
struct Walk<'a, 'b> {
    schema: &'a Schema,
    labels: &'b BTreeMap<&'a str, TripleId>,
    seen: BTreeSet<Frame>,
    pending: Vec<Frame>,
}

impl Walk<'_, '_> {
    /// Queues an expression that this shape has not read in this context. Each
    /// queued expression costs one step, so shared syntax is read once.
    fn visit(&mut self, frame: Frame, work: &mut Work<'_>) -> Result<(), Refusal> {
        if self.seen.contains(&frame) {
            return Ok(());
        }
        work.step()?;
        let entries = self.seen.len();
        work.hold_nested(entailkit_core::entered::<Frame>(entries, 1))?;
        self.seen.insert(frame);
        work.push_nested(&mut self.pending, frame)?;
        Ok(())
    }

    fn read(
        &mut self,
        frame: Frame,
        from: ShapeId,
        work: &mut Work<'_>,
        dependencies: &mut BTreeSet<Dependency>,
        nestings: &mut BTreeSet<Nesting>,
        errors: &mut BTreeSet<StructureError>,
    ) -> Result<(), Refusal> {
        match frame {
            Frame::Shape {
                expr,
                context,
                reference_only,
            } => {
                let found = self.read_shape(expr, context, reference_only, work, nestings)?;
                if let Some(to) = found {
                    work.step()?;
                    let found = Dependency {
                        from,
                        to,
                        negated: context.negated || context.forced,
                        reference_only,
                    };
                    if !dependencies.contains(&found) {
                        work.enter::<Dependency>(dependencies.len())?;
                        dependencies.insert(found);
                    }
                }
                Ok(())
            }
            Frame::Triple { triple, context } => self.read_triple(triple, context, work, errors),
        }
    }

    /// Queues the parts of a shape expression, records the nesting of a shape
    /// expression under a constraint, and returns the shape it refers to, if
    /// it is a reference.
    fn read_shape(
        &mut self,
        expr: ExprId,
        context: Context,
        reference_only: bool,
        work: &mut Work<'_>,
        nestings: &mut BTreeSet<Nesting>,
    ) -> Result<Option<ShapeId>, Refusal> {
        let schema = self.schema;
        let shape = |expr, context| Frame::Shape {
            expr,
            context,
            reference_only,
        };
        match schema.exprs.get(expr.0) {
            Some(ShapeExpr::And(parts) | ShapeExpr::Or(parts)) => {
                for &part in parts {
                    self.visit(shape(part, context), work)?;
                }
            }
            Some(&ShapeExpr::Not(part)) => {
                let context = Context {
                    negated: !context.negated,
                    local: !context.local,
                    ..context
                };
                self.visit(shape(part, context), work)?;
            }
            Some(&ShapeExpr::Ref(to)) => return Ok(Some(to)),
            Some(ShapeExpr::Shape(shape_expr)) => {
                if let Some(from) = context.owner {
                    let nesting = Nesting {
                        from,
                        to: expr,
                        negated: context.local || context.forced,
                        via: context.via,
                    };
                    if !nestings.contains(&nesting) {
                        work.enter::<Nesting>(nestings.len())?;
                        nestings.insert(nesting);
                    }
                }
                if let Some(triple) = shape_expr.expression {
                    let context = Context {
                        owner: Some(expr),
                        local: false,
                        via: None,
                        ..context
                    };
                    self.visit(Frame::Triple { triple, context }, work)?;
                }
            }
            Some(ShapeExpr::Node(_)) | None => {}
        }
        Ok(None)
    }

    /// Queues the parts of a triple expression, or the value of a constraint.
    fn read_triple(
        &mut self,
        triple: TripleId,
        context: Context,
        work: &mut Work<'_>,
        errors: &mut BTreeSet<StructureError>,
    ) -> Result<(), Refusal> {
        let schema = self.schema;
        let part = |triple| Frame::Triple { triple, context };
        match schema.triples.get(triple.0).map(|(_, triple)| triple) {
            Some(TripleExpr::EachOf { parts, .. } | TripleExpr::OneOf { parts, .. }) => {
                for &triple in parts {
                    self.visit(part(triple), work)?;
                }
            }
            Some(&TripleExpr::Repeat { part: inner, .. }) => {
                self.visit(part(inner), work)?;
            }
            Some(TripleExpr::Include(label)) => match self.labels.get(&**label) {
                Some(&target) => {
                    let context = Context {
                        via: Some(target),
                        ..context
                    };
                    self.visit(
                        Frame::Triple {
                            triple: target,
                            context,
                        },
                        work,
                    )?;
                }
                None => {
                    errors.insert(StructureError::UndefinedInclusion(label.clone()));
                }
            },
            Some(TripleExpr::Constraint {
                predicate,
                value: Some(value),
                ..
            }) => {
                let extra = match context.owner.and_then(|owner| schema.exprs.get(owner.0)) {
                    Some(ShapeExpr::Shape(shape)) => {
                        work.steps(shape.extra.len())?;
                        shape.extra.contains(predicate)
                    }
                    _ => false,
                };
                let context = Context {
                    forced: context.forced || extra,
                    ..context
                };
                self.visit(
                    Frame::Shape {
                        expr: *value,
                        context,
                        reference_only: false,
                    },
                    work,
                )?;
            }
            Some(TripleExpr::Constraint { value: None, .. }) | None => {}
        }
        Ok(())
    }
}
