// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The structural requirements of a schema and the dependencies between its
//! shapes.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{Components, components};

use crate::syntax::{ExprId, Schema, ShapeExpr, ShapeId, TripleExpr, TripleId};
use crate::{Meter, Refusal};

/// That one shape's definition refers to another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Dependency {
    /// The declaring shape.
    pub from: ShapeId,
    /// The shape referred to.
    pub to: ShapeId,
    /// Whether the reference is under an odd number of negations, counting a
    /// forward constraint on an `EXTRA` predicate as one.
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
}

pub(crate) struct Analysis {
    pub(crate) dependencies: Vec<Dependency>,
    pub(crate) order: Vec<ShapeId>,
    pub(crate) recursive: Vec<bool>,
}

/// An expression still to be read, with the context that reaches it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Frame {
    Shape {
        expr: ExprId,
        negated: bool,
        reference_only: bool,
    },
    /// A triple expression under the shape expression that owns its `EXTRA`.
    Triple {
        triple: TripleId,
        owner: ExprId,
        negated: bool,
    },
}

pub(crate) fn analyze(schema: &Schema, meter: &mut Meter) -> Result<Analysis, Refusal> {
    let mut errors = BTreeSet::new();
    let labels = triple_labels(schema, meter, &mut errors)?;
    let mut dependencies = BTreeSet::new();
    for (from, (definition, label)) in schema.definitions.iter().zip(&schema.labels).enumerate() {
        meter.step()?;
        let Some(definition) = *definition else {
            errors.insert(StructureError::UndefinedShape(label.clone()));
            continue;
        };
        let from = ShapeId(from);
        let mut walk = Walk {
            schema,
            labels: &labels,
            seen: BTreeSet::new(),
            pending: Vec::new(),
        };
        walk.visit(
            Frame::Shape {
                expr: definition,
                negated: false,
                reference_only: true,
            },
            meter,
        )?;
        while let Some(frame) = walk.pending.pop() {
            walk.read(frame, from, meter, &mut dependencies, &mut errors)?;
        }
    }
    // An inclusion that no shape reaches must still name an expression.
    for (_, triple) in &schema.triples {
        meter.step()?;
        if let TripleExpr::Include(label) = triple
            && !labels.contains_key(&**label)
        {
            errors.insert(StructureError::UndefinedInclusion(label.clone()));
        }
    }

    let dependencies: Vec<Dependency> = dependencies.into_iter().collect();
    let shapes = schema.labels.len();
    let all = parts(shapes, &dependencies, |_| true, meter)?;
    let unguarded = parts(shapes, &dependencies, |edge| edge.reference_only, meter)?;
    let mut recursive = alloc::vec![false; shapes];
    for edge in &dependencies {
        meter.step()?;
        let name = |shape: ShapeId| schema.labels.get(shape.0).cloned();
        if same_part(&all, edge) {
            if let Some(slot) = recursive.get_mut(edge.from.0) {
                *slot = true;
            }
            if edge.negated {
                errors.extend(name(edge.to).map(StructureError::NegatedCycle));
            }
        }
        if edge.reference_only && same_part(&unguarded, edge) {
            errors.extend(name(edge.from).map(StructureError::ReferenceCycle));
        }
    }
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
    })
}

/// Whether both ends of a dependency lie in one strongly connected part, so
/// that the dependency lies on a cycle.
fn same_part(found: &Components, edge: &Dependency) -> bool {
    found.part.get(edge.from.0) == found.part.get(edge.to.0)
}

/// The strongly connected parts of the dependencies that `counted` admits.
/// `dependencies` is sorted by its declaring shape.
fn parts(
    shapes: usize,
    dependencies: &[Dependency],
    counted: impl Fn(&Dependency) -> bool,
    meter: &mut Meter,
) -> Result<Components, Refusal> {
    let mut targets: Vec<Vec<usize>> = alloc::vec![Vec::new(); shapes];
    for edge in dependencies.iter().filter(|edge| counted(edge)) {
        meter.step()?;
        if let Some(list) = targets.get_mut(edge.from.0) {
            list.push(edge.to.0);
        }
    }
    components(
        shapes,
        |node, place| targets.get(node)?.get(place).copied(),
        || meter.step(),
    )
}

/// The triple expression of each label.
fn triple_labels<'a>(
    schema: &'a Schema,
    meter: &mut Meter,
    errors: &mut BTreeSet<StructureError>,
) -> Result<BTreeMap<&'a str, TripleId>, Refusal> {
    let shapes: BTreeSet<&str> = schema.labels.iter().map(|label| &**label).collect();
    let mut labels = BTreeMap::new();
    for (position, (label, _)) in schema.triples.iter().enumerate() {
        meter.step()?;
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
    fn visit(&mut self, frame: Frame, meter: &mut Meter) -> Result<(), Refusal> {
        if self.seen.insert(frame) {
            meter.step()?;
            self.pending.push(frame);
        }
        Ok(())
    }

    fn read(
        &mut self,
        frame: Frame,
        from: ShapeId,
        meter: &mut Meter,
        dependencies: &mut BTreeSet<Dependency>,
        errors: &mut BTreeSet<StructureError>,
    ) -> Result<(), Refusal> {
        match frame {
            Frame::Shape {
                expr,
                negated,
                reference_only,
            } => {
                let found = self.read_shape(expr, negated, reference_only, meter)?;
                if let Some(to) = found {
                    meter.step()?;
                    dependencies.insert(Dependency {
                        from,
                        to,
                        negated,
                        reference_only,
                    });
                }
                Ok(())
            }
            Frame::Triple {
                triple,
                owner,
                negated,
            } => self.read_triple(triple, owner, negated, meter, errors),
        }
    }

    /// Queues the parts of a shape expression and returns the shape it refers
    /// to, if it is a reference.
    fn read_shape(
        &mut self,
        expr: ExprId,
        negated: bool,
        reference_only: bool,
        meter: &mut Meter,
    ) -> Result<Option<ShapeId>, Refusal> {
        let schema = self.schema;
        let shape = |expr| Frame::Shape {
            expr,
            negated,
            reference_only,
        };
        match schema.exprs.get(expr.0) {
            Some(ShapeExpr::And(parts) | ShapeExpr::Or(parts)) => {
                for &part in parts {
                    self.visit(shape(part), meter)?;
                }
            }
            Some(&ShapeExpr::Not(part)) => self.visit(
                Frame::Shape {
                    expr: part,
                    negated: !negated,
                    reference_only,
                },
                meter,
            )?,
            Some(&ShapeExpr::Ref(to)) => return Ok(Some(to)),
            Some(&ShapeExpr::Shape {
                expression: Some(triple),
                ..
            }) => self.visit(
                Frame::Triple {
                    triple,
                    owner: expr,
                    negated,
                },
                meter,
            )?,
            Some(ShapeExpr::Node(_) | ShapeExpr::Shape { .. }) | None => {}
        }
        Ok(None)
    }

    /// Queues the parts of a triple expression, or the value of a constraint.
    fn read_triple(
        &mut self,
        triple: TripleId,
        owner: ExprId,
        negated: bool,
        meter: &mut Meter,
        errors: &mut BTreeSet<StructureError>,
    ) -> Result<(), Refusal> {
        let schema = self.schema;
        let part = |triple| Frame::Triple {
            triple,
            owner,
            negated,
        };
        match schema.triples.get(triple.0).map(|(_, triple)| triple) {
            Some(TripleExpr::EachOf(parts) | TripleExpr::OneOf(parts)) => {
                for &triple in parts {
                    self.visit(part(triple), meter)?;
                }
            }
            Some(&TripleExpr::Repeat { part: inner, .. }) => {
                self.visit(part(inner), meter)?;
            }
            Some(TripleExpr::Include(label)) => match self.labels.get(&**label) {
                Some(&triple) => self.visit(part(triple), meter)?,
                None => {
                    errors.insert(StructureError::UndefinedInclusion(label.clone()));
                }
            },
            Some(TripleExpr::Constraint {
                inverse,
                predicate,
                value: Some(value),
            }) => {
                let extra = matches!(
                    schema.exprs.get(owner.0),
                    Some(ShapeExpr::Shape { extra, .. }) if extra.contains(predicate)
                );
                self.visit(
                    Frame::Shape {
                        expr: *value,
                        negated: negated ^ (extra && !inverse),
                        reference_only: false,
                    },
                    meter,
                )?;
            }
            Some(TripleExpr::Constraint { value: None, .. }) | None => {}
        }
        Ok(())
    }
}
