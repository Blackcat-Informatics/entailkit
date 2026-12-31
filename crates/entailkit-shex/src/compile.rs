// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The occurrences of triple expressions in a shape.
//!
//! A schema stores each triple expression once. A shape matches occurrences:
//! an expression that is included twice takes part twice, with counts of its
//! own. A [`Body`] lists the occurrences of one shape, each before its parts,
//! so each covers a run of consecutive slots and a walk needs no recursion.

use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::bytes_of;

use crate::Refusal;
use crate::structure::Analysis;
use crate::syntax::{ExprId, Schema, Shape, ShapeExpr, TripleExpr, TripleId};
use crate::work::Work;

/// The whole of an occurrence that is part of none.
const ROOT: u32 = u32::MAX;

/// One occurrence of a triple expression that is not an inclusion.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Occurrence {
    pub(crate) triple: TripleId,
    /// The occurrence that this one is part of. The first occurrence is part
    /// of none, and its number here names none.
    pub(crate) whole: u32,
    /// The slots of the constraints that the occurrence covers.
    pub(crate) first: u32,
    pub(crate) end: u32,
}

/// The slots that share a predicate and a direction.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Group {
    pub(crate) inverse: bool,
    /// A constraint with the predicate.
    pub(crate) triple: TripleId,
    /// Whether a triple that no slot takes may be left: one that enters the
    /// node, or one whose predicate the shape names as extra.
    pub(crate) spare: bool,
    /// The run of the group in [`Body::grouped`].
    pub(crate) first: u32,
    pub(crate) end: u32,
}

/// What one shape matches.
#[derive(Debug, Default)]
pub(crate) struct Body {
    /// Each occurrence before its parts, in the order of the syntax.
    pub(crate) occurrences: Vec<Occurrence>,
    /// The constraint of each slot, in the same order.
    pub(crate) slots: Vec<TripleId>,
    /// Sorted by direction and predicate, forward first.
    pub(crate) groups: Vec<Group>,
    /// The slots by group, in ascending order within each.
    pub(crate) grouped: Vec<u32>,
}

/// The direction and the predicate of a constraint.
pub(crate) fn arc(schema: &Schema, triple: TripleId) -> (bool, &str) {
    match schema.triples.get(triple.0) {
        Some((
            _,
            TripleExpr::Constraint {
                inverse, predicate, ..
            },
        )) => (*inverse, predicate),
        _ => (false, ""),
    }
}

/// The occurrences and the slots that one triple expression expands to, or
/// `None` when a number of 64 bits does not hold them.
type Width = Option<(u64, u64)>;

fn widths(
    schema: &Schema,
    analysis: &Analysis,
    work: &mut Work<'_>,
) -> Result<Vec<Width>, Refusal> {
    work.hold(bytes_of::<Width>(schema.triples.len()))?;
    let mut widths: Vec<Width> = vec![None; schema.triples.len()];
    // Every expression comes after those it is made of or includes.
    for &at in &analysis.expansion {
        work.step()?;
        let Some((_, triple)) = schema.triples.get(at) else {
            continue;
        };
        let of = |at: usize| widths.get(at).copied().flatten();
        let width = match triple {
            TripleExpr::Constraint { .. } => Some((1, 1)),
            TripleExpr::Include(_) => analysis.target(at).and_then(|target| of(target.0)),
            whole => {
                work.steps(whole.parts().len())?;
                whole.parts().iter().try_fold((1_u64, 0_u64), |sum, part| {
                    let width = of(part.0)?;
                    Some((sum.0.checked_add(width.0)?, sum.1.checked_add(width.1)?))
                })
            }
        };
        if let Some(slot) = widths.get_mut(at) {
            *slot = width;
        }
    }
    Ok(widths)
}

/// Compiles every shape of a schema and returns the bytes that the bodies
/// request. The occurrences of a shape are counted, and their steps and bytes
/// reserved, before any is made.
pub(crate) fn compile(
    schema: &Schema,
    analysis: &Analysis,
    work: &mut Work<'_>,
) -> Result<(Vec<Option<Body>>, u64), Refusal> {
    let widths = widths(schema, analysis, work)?;
    let mut memory = bytes_of::<Option<Body>>(schema.exprs.len());
    work.hold(memory)?;
    let mut bodies = Vec::with_capacity(schema.exprs.len());
    for (at, expr) in schema.exprs.iter().enumerate() {
        work.step()?;
        let ShapeExpr::Shape(shape) = expr else {
            bodies.push(None);
            continue;
        };
        let mut body = Body::default();
        if let Some(root) = shape.expression {
            let width = widths.get(root.0).copied().flatten();
            let narrow = |count: u64| u32::try_from(count).ok().filter(|&count| count < ROOT);
            let sizes = width.and_then(|(all, slots)| Some((narrow(all)?, narrow(slots)?)));
            let (all, slots) = sizes.ok_or(Refusal::Width(ExprId(at)))?;
            let (all, slots) = (all as usize, slots as usize);
            // One step makes an occurrence, and two place a slot in its group.
            work.steps(all.saturating_add(slots.saturating_mul(2)))?;
            let bytes = bytes_of::<Occurrence>(all)
                .saturating_add(bytes_of::<TripleId>(slots))
                .saturating_add(bytes_of::<Group>(slots))
                .saturating_add(bytes_of::<u32>(slots));
            work.hold(bytes)?;
            memory = memory.saturating_add(bytes);
            body.occurrences.reserve_exact(all);
            body.slots.reserve_exact(slots);
            body.groups.reserve_exact(slots);
            body.grouped.reserve_exact(slots);
            expand(schema, analysis, root, &widths, &mut body, work)?;
            group(schema, shape, &mut body, work)?;
        }
        bodies.push(Some(body));
    }
    Ok((bodies, memory))
}

/// Lists the occurrences of a triple expression in a body with room for them.
fn expand(
    schema: &Schema,
    analysis: &Analysis,
    root: TripleId,
    widths: &[Width],
    body: &mut Body,
    work: &mut Work<'_>,
) -> Result<(), Refusal> {
    // The numbers fit, because the counts of the body do.
    let number = |count: usize| u32::try_from(count).unwrap_or(ROOT);
    let mark = work.nested();
    let mut pending = Vec::new();
    work.push_nested(&mut pending, (root, ROOT))?;
    while let Some((mut triple, whole)) = pending.pop() {
        while let Some(target) = analysis.target(triple.0) {
            work.step()?;
            triple = target;
        }
        let Some((_, expr)) = schema.triples.get(triple.0) else {
            continue;
        };
        let (first, at) = (number(body.slots.len()), number(body.occurrences.len()));
        let covered = widths
            .get(triple.0)
            .copied()
            .flatten()
            .unwrap_or_default()
            .1;
        body.occurrences.push(Occurrence {
            triple,
            whole,
            first,
            end: first.saturating_add(u32::try_from(covered).unwrap_or(ROOT)),
        });
        if matches!(expr, TripleExpr::Constraint { .. }) {
            body.slots.push(triple);
            body.grouped.push(first);
        }
        for &part in expr.parts().iter().rev() {
            work.push_nested(&mut pending, (part, at))?;
        }
    }
    work.rewind_nested(mark);
    Ok(())
}

/// Sorts the slots by direction and predicate and marks each run.
fn group(
    schema: &Schema,
    shape: &Shape,
    body: &mut Body,
    work: &mut Work<'_>,
) -> Result<(), Refusal> {
    let Body {
        slots,
        groups,
        grouped,
        ..
    } = body;
    let constraint = |slot: u32| slots.get(slot as usize).copied().unwrap_or(TripleId(0));
    grouped.sort_unstable_by(|&left, &right| {
        let (first, second) = (constraint(left), constraint(right));
        let order = arc(schema, first).cmp(&arc(schema, second));
        order.then(left.cmp(&right))
    });
    let mut previous = None;
    for (place, &slot) in (0_u32..).zip(grouped.iter()) {
        let triple = constraint(slot);
        let key = arc(schema, triple);
        if previous == Some(key) {
            if let Some(group) = groups.last_mut() {
                group.end = place + 1;
            }
            continue;
        }
        previous = Some(key);
        work.steps(shape.extra.len())?;
        groups.push(Group {
            inverse: key.0,
            triple,
            spare: key.0 || shape.extra.iter().any(|extra| **extra == *key.1),
            first: place,
            end: place + 1,
        });
    }
    Ok(())
}
