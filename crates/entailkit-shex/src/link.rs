// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Taking in the imports and the external declarations of a schema.

use alloc::borrow::Cow;
use alloc::boxed::Box;
use alloc::collections::{BTreeSet, VecDeque};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{Digest, bytes_of, entered, map_bytes};

use crate::Refusal;
use crate::syntax::{
    Builder, Definition, ExprId, Part, Schema, Shape, ShapeExpr, ShapeId, TripleExpr, TripleId,
};
use crate::work::Work;

/// What a host supplies for the names that a schema leaves open.
///
/// Admission asks for each import once, breadth first in the order named,
/// and then for each external declaration once, in the order declared.
pub trait Resolver {
    /// Identifies what the resolver returns. Two resolvers with one identity
    /// return equal schemas for equal names.
    fn identity(&self) -> Digest;

    /// The schema that an import names, or `None` when there is none.
    fn import(&self, name: &str) -> Option<Schema>;

    /// A schema that defines the external declaration `label` under the same
    /// label, or `None` when there is none. Only that definition is taken,
    /// and its references are to the shapes of the schema that asks. It may
    /// include a labelled triple expression that lies within it or in the
    /// schema that asks. One that lies elsewhere in the returned schema is not
    /// taken, and a definition that includes it is refused.
    fn external(&self, label: &str) -> Option<Schema>;
}

/// The resolver of a schema that names nothing outside itself.
#[derive(Debug, Clone, Copy, Default)]
pub struct Closed;

impl Resolver for Closed {
    fn identity(&self) -> Digest {
        Digest::of(b"entailkit-shex closed resolver")
    }

    fn import(&self, _: &str) -> Option<Schema> {
        None
    }

    fn external(&self, _: &str) -> Option<Schema> {
        None
    }
}

/// The schema with everything it names: the schema itself when it names
/// nothing outside itself, and otherwise a new one that owns every part.
pub(crate) fn link<'a>(
    schema: &'a Schema,
    resolver: &dyn Resolver,
    work: &mut Work<'_>,
) -> Result<Cow<'a, Schema>, Refusal> {
    let external = |definition: &Definition| *definition == Definition::External;
    if schema.imports.is_empty() && !schema.definitions.iter().any(external) {
        return Ok(Cow::Borrowed(schema));
    }
    let mut builder = Builder::default();
    let mut merged = Merge {
        builder: &mut builder,
        work,
    };
    merged.take(schema, None, true)?;
    let mut seen: BTreeSet<Box<str>> = BTreeSet::new();
    let mut waiting: VecDeque<Box<str>> = schema.imports.iter().cloned().collect();
    while let Some(name) = waiting.pop_front() {
        merged.work.step()?;
        if seen.contains(&name) {
            continue;
        }
        let imported = resolver
            .import(&name)
            .ok_or_else(|| Refusal::Import(name.clone()))?;
        merged.work.hold(name.len() as u64)?;
        seen.insert(name);
        for next in &imported.imports {
            merged
                .work
                .hold(bytes_of::<Box<str>>(1) + next.len() as u64)?;
            waiting.push_back(next.clone());
        }
        merged.take(&imported, None, false)?;
    }
    let mut at = 0;
    while let Some(&mut definition) = merged.builder.definition(ShapeId(at)) {
        merged.work.step()?;
        if definition == Definition::External {
            let label = merged.builder.label(ShapeId(at));
            let found = resolver.external(&label);
            let supplied = found.as_ref().and_then(|found| {
                let position = found.labels.iter().position(|name| *name == label)?;
                matches!(found.definitions.get(position), Some(Definition::Expr(_)))
                    .then_some((found, position))
            });
            let Some((found, position)) = supplied else {
                return Err(Refusal::External(label));
            };
            merged.take(found, Some(position), false)?;
        }
        at += 1;
    }
    Ok(Cow::Owned(builder.finish()))
}

struct Merge<'b, 'w, 'm> {
    builder: &'b mut Builder,
    work: &'w mut Work<'m>,
}

/// The parts of a schema that are taken in and those that are left.
#[derive(Clone, Copy, Default)]
struct Mark {
    taken: bool,
    left: bool,
}

impl Merge<'_, '_, '_> {
    /// Takes in a schema, or the one definition named by `only`, which then
    /// replaces an external declaration. The first schema taken in also
    /// gives its start.
    fn take(&mut self, from: &Schema, only: Option<usize>, root: bool) -> Result<(), Refusal> {
        let mut exprs = vec![Mark::default(); from.exprs.len()];
        let mut triples = vec![Mark::default(); from.triples.len()];
        self.work.hold(from.memory())?;
        let mut define = Vec::new();
        for (at, (label, definition)) in from.labels.iter().zip(&from.definitions).enumerate() {
            self.work.step()?;
            if only.is_some_and(|only| only != at) {
                continue;
            }
            let shape = self.builder.shape(label);
            let held = self.builder.definition(shape).map(|held| *held);
            let taken = match (held.unwrap_or(Definition::Missing), *definition) {
                (Definition::Missing, by) => {
                    define.push((shape, by));
                    true
                }
                (Definition::External, by @ Definition::Expr(_)) if only.is_some() => {
                    define.push((shape, by));
                    true
                }
                (_, Definition::Missing) | (Definition::External, Definition::External) => false,
                (Definition::Expr(held), Definition::Expr(by)) if self.same(held, from, by)? => {
                    false
                }
                _ => return Err(Refusal::Conflict(label.clone())),
            };
            if let Definition::Expr(id) = definition
                && let Some(mark) = exprs.get_mut(id.0)
            {
                mark.taken |= taken;
                mark.left |= !taken;
            }
        }
        if let Some(mark) = from.start.and_then(|start| exprs.get_mut(start.0)) {
            mark.taken |= root;
            mark.left |= !root;
        }
        // A part comes before every whole, so one pass backward carries the
        // marks to every part.
        for &part in from.order.iter().rev() {
            self.work.step()?;
            let mark = marked(&exprs, &triples, part);
            from.parts(part, |part| {
                let slot = match part {
                    Part::Expr(id) => exprs.get_mut(id.0),
                    Part::Triple(id) => triples.get_mut(id.0),
                };
                if let Some(slot) = slot {
                    slot.taken |= mark.taken;
                    slot.left |= mark.left;
                }
            });
        }
        let ids = self.copy(from, &exprs, &triples, only.is_some())?;
        for (shape, by) in define {
            let by = match by {
                Definition::Expr(id) => Definition::Expr(renamed(&ids.0, id.0, ExprId)),
                other => other,
            };
            if let Some(definition) = self.builder.definition(shape) {
                *definition = by;
            }
        }
        if root {
            let start = from.start.map(|start| renamed(&ids.0, start.0, ExprId));
            self.builder.head(start, &from.start_actions);
        }
        Ok(())
    }

    /// Copies the parts taken in, and those that belong to no declaration,
    /// unless one definition alone is wanted.
    fn copy(
        &mut self,
        from: &Schema,
        exprs: &[Mark],
        triples: &[Mark],
        alone: bool,
    ) -> Result<(Vec<usize>, Vec<usize>), Refusal> {
        let mut ids = (vec![0; exprs.len()], vec![0; triples.len()]);
        for &part in &from.order {
            self.work.step()?;
            let mark = marked(exprs, triples, part);
            if !mark.taken && (mark.left || alone) {
                continue;
            }
            match part {
                Part::Expr(id) => {
                    let Some(expr) = from.exprs.get(id.0) else {
                        continue;
                    };
                    let expr = self.expr(from, expr, &ids);
                    if let Some(slot) = ids.0.get_mut(id.0) {
                        *slot = self.builder.push_expr(expr).0;
                    }
                }
                Part::Triple(id) => {
                    let Some((label, triple)) = from.triples.get(id.0) else {
                        continue;
                    };
                    let triple = rename_triple(triple, &ids);
                    if let Some(slot) = ids.1.get_mut(id.0) {
                        *slot = self.builder.push_triple(label.as_deref(), triple).0;
                    }
                }
            }
        }
        Ok(ids)
    }

    fn expr(
        &mut self,
        from: &Schema,
        expr: &ShapeExpr,
        ids: &(Vec<usize>, Vec<usize>),
    ) -> ShapeExpr {
        let parts = |parts: &[ExprId]| {
            let parts = parts.iter();
            parts.map(|part| renamed(&ids.0, part.0, ExprId)).collect()
        };
        match expr {
            ShapeExpr::And(list) => ShapeExpr::And(parts(list)),
            ShapeExpr::Or(list) => ShapeExpr::Or(parts(list)),
            ShapeExpr::Not(part) => ShapeExpr::Not(renamed(&ids.0, part.0, ExprId)),
            ShapeExpr::Ref(shape) => {
                ShapeExpr::Ref(self.builder.shape(from.label(*shape).unwrap_or_default()))
            }
            ShapeExpr::Node(node) => ShapeExpr::Node(node.clone()),
            ShapeExpr::Shape(shape) => ShapeExpr::Shape(Shape {
                expression: shape
                    .expression
                    .map(|part| renamed(&ids.1, part.0, TripleId)),
                ..shape.clone()
            }),
        }
    }

    /// Whether a definition already held and one of `from` have the same
    /// structure, with references compared by label.
    fn same(&mut self, held: ExprId, from: &Schema, by: ExprId) -> Result<bool, Refusal> {
        let mut pending = vec![(Part::Expr(held), Part::Expr(by))];
        let mut seen = BTreeSet::new();
        let mark = self.work.nested();
        while let Some(pair) = pending.pop() {
            self.work.step()?;
            if seen.contains(&pair) {
                continue;
            }
            self.work
                .hold_nested(entered::<(Part, Part)>(seen.len(), 1))?;
            seen.insert(pair);
            let (mut left, mut right) = (Vec::new(), Vec::new());
            self.builder.parts(pair.0, |part| left.push(part));
            from.parts(pair.1, |part| right.push(part));
            self.work
                .hold_nested(bytes_of::<Part>(left.len().saturating_mul(4)))?;
            if left.len() != right.len() || !self.builder.alike(pair.0, from, pair.1) {
                self.work.rewind_nested(mark);
                return Ok(false);
            }
            pending.extend(left.into_iter().zip(right));
        }
        self.work.rewind_nested(mark);
        Ok(true)
    }
}

fn marked(exprs: &[Mark], triples: &[Mark], part: Part) -> Mark {
    let mark = match part {
        Part::Expr(id) => exprs.get(id.0),
        Part::Triple(id) => triples.get(id.0),
    };
    mark.copied().unwrap_or_default()
}

/// The new id of a part. Every part is copied before what is made of it.
fn renamed<T>(ids: &[usize], old: usize, id: impl Fn(usize) -> T) -> T {
    id(ids.get(old).copied().unwrap_or_default())
}

fn rename_triple(triple: &TripleExpr, ids: &(Vec<usize>, Vec<usize>)) -> TripleExpr {
    let mut triple = triple.clone();
    match &mut triple {
        TripleExpr::EachOf { parts, .. } | TripleExpr::OneOf { parts, .. } => {
            for part in parts {
                *part = renamed(&ids.1, part.0, TripleId);
            }
        }
        TripleExpr::Repeat { part, .. } => *part = renamed(&ids.1, part.0, TripleId),
        TripleExpr::Constraint { value, .. } => {
            *value = value.map(|value| renamed(&ids.0, value.0, ExprId));
        }
        TripleExpr::Include(_) => {}
    }
    triple
}

impl Schema {
    /// The most bytes that a copy of the schema requests, with the marks and
    /// the new ids of its parts and the index of its labels.
    pub(crate) fn memory(&self) -> u64 {
        let texts = self.labels.iter().map(|label| 2 * label.len() as u64);
        let parts = self.exprs.iter().map(|expr| match expr {
            ShapeExpr::And(parts) | ShapeExpr::Or(parts) => bytes_of::<ExprId>(parts.len()),
            ShapeExpr::Shape(shape) => shape.memory(),
            ShapeExpr::Node(node) => node.memory(),
            ShapeExpr::Not(_) | ShapeExpr::Ref(_) => 0,
        });
        let triples = self.triples.iter().map(|(label, triple)| {
            let text = match triple {
                TripleExpr::Constraint { predicate, .. } => predicate.len(),
                TripleExpr::Include(label) => label.len(),
                _ => 0,
            };
            let named = label.as_ref().map_or(0, |label| label.len());
            bytes_of::<TripleId>(triple.parts().len())
                .saturating_add((text + named) as u64)
                .saturating_add(crate::syntax::actions_memory(triple.actions()))
        });
        // Each list doubles as it grows, and each part has a mark and an id.
        let lists = bytes_of::<ShapeExpr>(self.exprs.len())
            .saturating_add(bytes_of::<(Option<Box<str>>, TripleExpr)>(
                self.triples.len(),
            ))
            .saturating_add(bytes_of::<(Box<str>, Definition)>(self.labels.len()))
            .saturating_add(bytes_of::<(Part, Mark, usize)>(self.order.len()))
            .saturating_mul(3);
        let starts = crate::syntax::actions_memory(&self.start_actions);
        texts
            .chain(parts)
            .chain(triples)
            .chain(core::iter::once(starts))
            .fold(lists, u64::saturating_add)
            .saturating_add(map_bytes::<(Box<str>, ShapeId)>(self.labels.len()))
    }
}
