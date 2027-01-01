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
    /// A negated or `EXTRA`-forced step lies on a cycle that a reference to
    /// the shape is part of.
    NegatedCycle(Box<str>),
    /// The inclusion of the triple expression leads back to itself.
    InclusionCycle(Box<str>),
    /// A negated or `EXTRA`-forced step to a nested shape lies on a cycle that
    /// crosses the inclusion of the triple expression. A step that is a
    /// reference is a [`StructureError::NegatedCycle`] instead.
    NegatedInclusionCycle(Box<str>),
}

pub(crate) struct Analysis {
    pub(crate) dependencies: Vec<Dependency>,
    pub(crate) order: Vec<ShapeId>,
    pub(crate) recursive: Vec<bool>,
    /// Whether each shape expression lies on a cycle of references and nested
    /// shapes. The check of such an expression at a node is kept as a state,
    /// as the check of a declared shape is.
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

/// Whether a context lies under a negation, and under an `EXTRA` constraint.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Mark {
    /// Whether the parity of the `NOT`s above is odd.
    negated: bool,
    /// Whether a constraint whose predicate is `EXTRA` lies above.
    forced: bool,
}

/// The place of an expression in the walk.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Context {
    /// The shape expression whose triple expression holds the expression.
    owner: ExprId,
    /// The marks above the expression in the whole walk. A dependency under
    /// a mark is negated.
    whole: Mark,
    /// The marks above the expression within its owner. A nesting under a
    /// mark is negated.
    local: Mark,
    /// The inclusion through which the owner reaches the expression, if any.
    via: Option<TripleId>,
}

impl Context {
    /// The context of the expression that a walk starts with, which owns
    /// itself and has no marks above it.
    const fn root(owner: ExprId) -> Self {
        let clear = Mark {
            negated: false,
            forced: false,
        };
        Self {
            owner,
            whole: clear,
            local: clear,
            via: None,
        }
    }
}

/// An expression still to be read, with the context that reaches it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Frame {
    /// A shape expression. `reference_only` holds while no triple constraint
    /// lies above it. `root` marks the shape that a walk starts with, which
    /// is not a step from its owner.
    Shape {
        expr: ExprId,
        context: Context,
        reference_only: bool,
        root: bool,
    },
    /// A triple expression under the shape expression that owns it.
    Triple { triple: TripleId, context: Context },
}

/// A step from a shape expression to one that it reaches on a check at the
/// same node or along a triple: a reference to a declared shape, or a shape
/// expression nested in a constraint of its owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    /// The shape expression that makes the step.
    from: ExprId,
    /// The shape expression that the step reaches.
    to: ExprId,
    /// Whether the step lies under an odd number of negations within `from`,
    /// or under a constraint of `from` whose predicate is `EXTRA`.
    negated: bool,
    /// The inclusion through which `from` makes the step, if any.
    via: Option<TripleId>,
    /// The declared shape that the step refers to, when it is a reference.
    reference: Option<ShapeId>,
}

/// What the walks of the declared shapes and of the start expression find.
#[derive(Default)]
struct Found {
    dependencies: BTreeSet<Dependency>,
    edges: BTreeSet<Edge>,
    errors: BTreeSet<StructureError>,
}

pub(crate) fn analyze(schema: &Schema, work: &mut Work<'_>) -> Result<Analysis, Refusal> {
    let mut found = Found::default();
    let labels = triple_labels(schema, work, &mut found.errors)?;
    for (from, (definition, label)) in schema.definitions.iter().zip(&schema.labels).enumerate() {
        work.step()?;
        let Definition::Expr(definition) = *definition else {
            found
                .errors
                .insert(StructureError::UndefinedShape(label.clone()));
            continue;
        };
        read_root(
            schema,
            &labels,
            definition,
            Some(ShapeId(from)),
            work,
            &mut found,
        )?;
    }
    if let Some(start) = schema.start {
        read_root(schema, &labels, start, None, work, &mut found)?;
    }
    let Found {
        dependencies,
        edges,
        mut errors,
    } = found;
    let (targets, expansion) = inclusions(schema, &labels, work, &mut errors)?;

    work.hold(bytes_of::<Dependency>(dependencies.len()))?;
    let dependencies: Vec<Dependency> = dependencies.into_iter().collect();
    let shapes = schema.labels.len();
    work.hold(bytes_of::<(usize, usize)>(dependencies.len()).saturating_mul(2))?;
    let pairs: Vec<(usize, usize)> = dependencies
        .iter()
        .map(|edge| (edge.from.0, edge.to.0))
        .collect();
    let guarded: Vec<(usize, usize)> = dependencies
        .iter()
        .filter(|edge| edge.reference_only)
        .map(|edge| (edge.from.0, edge.to.0))
        .collect();
    let all = parts(shapes, &pairs, work)?;
    let unguarded = parts(shapes, &guarded, work)?;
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
    work.hold(bytes_of::<Edge>(edges.len()))?;
    let edges: Vec<Edge> = edges.into_iter().collect();
    let cyclic = cycles(schema, &edges, work, &mut errors)?;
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

/// Reads the expressions that one root reaches, and records what they find.
/// `from` is the declared shape that the root defines, if any: only a
/// declared shape has dependencies.
fn read_root(
    schema: &Schema,
    labels: &BTreeMap<&str, TripleId>,
    root: ExprId,
    from: Option<ShapeId>,
    work: &mut Work<'_>,
    found: &mut Found,
) -> Result<(), Refusal> {
    let mark = work.nested();
    let mut walk = Walk {
        schema,
        labels,
        seen: BTreeSet::new(),
        pending: Vec::new(),
    };
    walk.visit(
        Frame::Shape {
            expr: root,
            context: Context::root(root),
            reference_only: true,
            root: true,
        },
        work,
    )?;
    while let Some(frame) = walk.pending.pop() {
        walk.read(frame, from, work, found)?;
    }
    work.rewind_nested(mark);
    Ok(())
}

/// The shape expression that defines a declared shape, if it has one.
fn definition_expr(schema: &Schema, shape: ShapeId) -> Option<ExprId> {
    match schema.definitions.get(shape.0)? {
        Definition::Expr(expr) => Some(*expr),
        _ => None,
    }
}

/// Marks the shape expressions on a cycle of edges, and refuses a negated
/// edge on such a cycle.
fn cycles(
    schema: &Schema,
    edges: &[Edge],
    work: &mut Work<'_>,
    errors: &mut BTreeSet<StructureError>,
) -> Result<Vec<bool>, Refusal> {
    let exprs = schema.exprs.len();
    work.hold(bytes_of::<(usize, usize)>(edges.len()))?;
    let pairs: Vec<(usize, usize)> = edges.iter().map(|edge| (edge.from.0, edge.to.0)).collect();
    let found = parts(exprs, &pairs, work)?;
    work.hold(bytes_of::<bool>(exprs))?;
    let mut cyclic = alloc::vec![false; exprs];
    // The first inclusion and the first reference on the edges of each part.
    work.hold(bytes_of::<PartNames>(found.members.len()))?;
    let mut names = alloc::vec![PartNames::default(); found.members.len()];
    for edge in edges {
        work.step()?;
        let Some(part) = edge_part(&found, edge) else {
            continue;
        };
        for expr in [edge.from, edge.to] {
            if let Some(slot) = cyclic.get_mut(expr.0) {
                *slot = true;
            }
        }
        if let Some(first) = names.get_mut(part) {
            first.inclusion = first.inclusion.or(edge.via);
            first.reference = first.reference.or(edge.reference);
        }
    }
    for edge in edges {
        work.step()?;
        let Some(part) = edge_part(&found, edge) else {
            continue;
        };
        if edge.negated {
            let first = names.get(part).copied().unwrap_or_default();
            errors.extend(negated_cycle(schema, edge, first));
        }
    }
    Ok(cyclic)
}

/// The inclusion and the declared shape that the edges of one part name.
#[derive(Debug, Clone, Copy, Default)]
struct PartNames {
    inclusion: Option<TripleId>,
    reference: Option<ShapeId>,
}

/// The part of both ends of an edge, when they lie in one part: the edge then
/// lies on a cycle.
fn edge_part(found: &Components, edge: &Edge) -> Option<usize> {
    let part = *found.part.get(edge.from.0)?;
    (found.part.get(edge.to.0) == Some(&part)).then_some(part)
}

/// The refusal for a negated edge on a cycle. A reference names its declared
/// shape. A nested shape has no label, so its step names the inclusion that it
/// or its part crosses, or else the declared shape of a reference in the part.
fn negated_cycle(schema: &Schema, edge: &Edge, first: PartNames) -> Option<StructureError> {
    if edge.reference.is_none()
        && let Some(label) = inclusion_label(schema, edge.via.or(first.inclusion))
    {
        return Some(StructureError::NegatedInclusionCycle(label));
    }
    let reference = edge.reference.or(first.reference)?;
    schema
        .labels
        .get(reference.0)
        .cloned()
        .map(StructureError::NegatedCycle)
}

/// The label of the triple expression that an inclusion reaches.
fn inclusion_label(schema: &Schema, via: Option<TripleId>) -> Option<Box<str>> {
    schema.triples.get(via?.0)?.0.clone()
}

/// Records a step once, and counts it against the account.
fn record(work: &mut Work<'_>, edges: &mut BTreeSet<Edge>, edge: Edge) -> Result<(), Refusal> {
    if !edges.contains(&edge) {
        work.enter::<Edge>(edges.len())?;
        edges.insert(edge);
    }
    Ok(())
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

/// Whether both ends of an edge lie in one strongly connected part, so that
/// the edge lies on a cycle.
fn same_part(found: &Components, from: usize, to: usize) -> bool {
    found.part.get(from) == found.part.get(to)
}

/// The strongly connected parts of a graph whose nodes are numbered from zero
/// to `nodes`, and whose edges are the pairs of nodes given.
fn parts(
    nodes: usize,
    edges: &[(usize, usize)],
    work: &mut Work<'_>,
) -> Result<Components, Refusal> {
    for bytes in components_bytes(nodes) {
        work.hold(bytes)?;
    }
    let listed = entailkit_core::lists_bytes::<usize>(nodes, edges.len());
    work.hold(listed.saturating_add(bytes_of::<Vec<usize>>(nodes)))?;
    let mut targets: Vec<Vec<usize>> = alloc::vec![Vec::new(); nodes];
    for &(from, to) in edges {
        work.step()?;
        if let Some(list) = targets.get_mut(from) {
            list.push(to);
        }
    }
    let next = |node: usize, place: usize| targets.get(node)?.get(place).copied();
    Ok(components(nodes, next, || work.step())?)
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

/// The reading of the expressions that one root reaches.
struct Walk<'a, 'b> {
    schema: &'a Schema,
    labels: &'b BTreeMap<&'a str, TripleId>,
    seen: BTreeSet<Frame>,
    pending: Vec<Frame>,
}

impl Walk<'_, '_> {
    /// Queues an expression that this walk has not read in this context. Each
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
        from: Option<ShapeId>,
        work: &mut Work<'_>,
        found: &mut Found,
    ) -> Result<(), Refusal> {
        match frame {
            Frame::Shape {
                expr,
                context,
                reference_only,
                root,
            } => {
                let reached =
                    self.read_shape(expr, context, (reference_only, root), work, found)?;
                if let (Some(from), Some(to)) = (from, reached) {
                    work.step()?;
                    let dependency = Dependency {
                        from,
                        to,
                        negated: context.whole.negated || context.whole.forced,
                        reference_only,
                    };
                    if !found.dependencies.contains(&dependency) {
                        work.enter::<Dependency>(found.dependencies.len())?;
                        found.dependencies.insert(dependency);
                    }
                }
                Ok(())
            }
            Frame::Triple { triple, context } => self.read_triple(triple, context, work, found),
        }
    }

    /// Queues the parts of a shape expression, records each step it makes to
    /// another shape expression, and returns the declared shape it refers to,
    /// if it is a reference. `flags` holds whether no triple constraint lies
    /// above the expression, and whether it is the root of its walk.
    fn read_shape(
        &mut self,
        expr: ExprId,
        context: Context,
        flags: (bool, bool),
        work: &mut Work<'_>,
        found: &mut Found,
    ) -> Result<Option<ShapeId>, Refusal> {
        let (reference_only, root) = flags;
        let schema = self.schema;
        let shape = |expr, context| Frame::Shape {
            expr,
            context,
            reference_only,
            root: false,
        };
        let local = context.local.negated || context.local.forced;
        match schema.exprs.get(expr.0) {
            Some(ShapeExpr::And(parts) | ShapeExpr::Or(parts)) => {
                for &part in parts {
                    self.visit(shape(part, context), work)?;
                }
            }
            Some(&ShapeExpr::Not(part)) => {
                let context = Context {
                    whole: Mark {
                        negated: !context.whole.negated,
                        ..context.whole
                    },
                    local: Mark {
                        negated: !context.local.negated,
                        ..context.local
                    },
                    ..context
                };
                self.visit(shape(part, context), work)?;
            }
            Some(&ShapeExpr::Ref(to)) => {
                if let Some(target) = definition_expr(schema, to) {
                    let edge = Edge {
                        from: context.owner,
                        to: target,
                        negated: local,
                        via: context.via,
                        reference: Some(to),
                    };
                    record(work, &mut found.edges, edge)?;
                }
                return Ok(Some(to));
            }
            Some(ShapeExpr::Shape(shape_expr)) => {
                // The root of a walk is the shape itself, not a step to it.
                if !root {
                    let edge = Edge {
                        from: context.owner,
                        to: expr,
                        negated: local,
                        via: context.via,
                        reference: None,
                    };
                    record(work, &mut found.edges, edge)?;
                }
                if let Some(triple) = shape_expr.expression {
                    let body = Context {
                        owner: expr,
                        local: Mark {
                            negated: false,
                            forced: false,
                        },
                        via: None,
                        ..context
                    };
                    self.visit(
                        Frame::Triple {
                            triple,
                            context: body,
                        },
                        work,
                    )?;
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
        found: &mut Found,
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
                    let included = Context {
                        via: Some(target),
                        ..context
                    };
                    self.visit(
                        Frame::Triple {
                            triple: target,
                            context: included,
                        },
                        work,
                    )?;
                }
                None => {
                    found
                        .errors
                        .insert(StructureError::UndefinedInclusion(label.clone()));
                }
            },
            Some(TripleExpr::Constraint {
                predicate,
                value: Some(value),
                ..
            }) => {
                let extra = match schema.exprs.get(context.owner.0) {
                    Some(ShapeExpr::Shape(shape)) => {
                        work.steps(shape.extra.len())?;
                        shape.extra.contains(predicate)
                    }
                    _ => false,
                };
                let under = Context {
                    whole: Mark {
                        forced: context.whole.forced || extra,
                        ..context.whole
                    },
                    local: Mark {
                        forced: context.local.forced || extra,
                        ..context.local
                    },
                    ..context
                };
                self.visit(
                    Frame::Shape {
                        expr: *value,
                        context: under,
                        reference_only: false,
                        root: false,
                    },
                    work,
                )?;
            }
            Some(TripleExpr::Constraint { value: None, .. }) | None => {}
        }
        Ok(())
    }
}
