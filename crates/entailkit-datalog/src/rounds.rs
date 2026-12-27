// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The seed and the commits of each stratum.
//!
//! A stratum is seeded with the rows its asserted claims state. Each later
//! commit applies every rule of the stratum to the facts the commit before
//! it added, and adds the facts those applications conclude. A relation
//! keeps its rows in sorted runs: a commit stores the rows it adds as one
//! run, and the newest run of a relation holds the rows of the last
//! commit.
//!
//! The state changes only when a seed or a commit is applied whole. Its
//! work is spent first, so a refused reservation leaves the state as the
//! step before left it.
//!
//! A commit reserves a step for each rule it reads, the width of each
//! application and a step for each body literal an application reads,
//! before the work of the join step of that literal. Its work is therefore
//! bounded by its steps whatever the rules hold.

use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use entailkit_evidence::Mismatch;
use entailkit_ir::ScopeId;
use entailkit_relations::{Run, Slot, Solutions, Weight};
use entailkit_terms::TermId;

use crate::Halt;
use crate::commit::{self, Part};
use crate::program::{Plan, Program, Reader, Stratum, Subgoal};
use crate::state::{Dictionary, Materialization, SETTLED};

/// The patterns of a rule with an id for each constant.
pub(crate) struct Lowered {
    /// The pattern of each body literal.
    body: Vec<Vec<Slot<u32>>>,
    /// The pattern of the head.
    head: Vec<Slot<u32>>,
}

/// Gives the patterns of rules the ids of their constants. A pattern costs
/// a step for each position and one more for each constant.
pub(crate) fn lower(
    plans: &[Plan],
    dictionary: &Dictionary,
    reader: &mut Reader<'_, '_>,
) -> Result<Vec<Lowered>, Halt> {
    let mut rules = Vec::with_capacity(plans.len());
    for plan in plans {
        let mut body = Vec::with_capacity(plan.body.len());
        for subgoal in &plan.body {
            body.push(lowered(&subgoal.pattern, dictionary, reader)?);
        }
        let head = lowered(&plan.pattern, dictionary, reader)?;
        rules.push(Lowered { body, head });
    }
    Ok(rules)
}

/// Gives one pattern the ids of its constants.
pub(crate) fn lowered(
    pattern: &[Slot<TermId>],
    dictionary: &Dictionary,
    reader: &mut Reader<'_, '_>,
) -> Result<Vec<Slot<u32>>, Halt> {
    let constant = |slot: &&Slot<TermId>| matches!(slot, Slot::Constant(_));
    let constants = pattern.iter().filter(constant).count();
    let steps = (pattern.len() as u64).saturating_add(constants as u64);
    reader.meter.reserve(steps)?;
    let id = |slot: &Slot<TermId>| match *slot {
        Slot::Constant(term) => dictionary.id(term).map(Slot::Constant),
        Slot::Variable(variable) => Some(Slot::Variable(variable)),
    };
    let lowered: Option<Vec<_>> = pattern.iter().map(id).collect();
    lowered.ok_or(Halt::Failed(Mismatch::Foreign))
}

/// Takes the state to the end of its last stratum.
pub(crate) fn run(
    program: &Program<'_>,
    lowered: &[Vec<Lowered>],
    state: &mut Materialization,
    reader: &mut Reader<'_, '_>,
    selected: &BTreeSet<ScopeId>,
) -> Result<(), Halt> {
    while let Some(stratum) = program.strata.get(state.stratum) {
        if state.commit == 0 {
            seed(program, stratum, state, reader, selected)?;
        } else {
            let lowered = lowered.get(state.stratum);
            let lowered = lowered.ok_or(Halt::Failed(Mismatch::Length))?;
            advance(stratum, lowered, state, reader)?;
        }
        reader.meter.applied();
    }
    Ok(())
}

/// Reads the stated rows of each relation of a stratum that has none read
/// yet, and makes a fact of each.
///
/// A relation that was read before keeps its rows, and a change of the
/// selected scopes has left them in its newest run. The first commit
/// after the seed therefore reads every row of the stratum as new.
pub(crate) fn seed(
    program: &Program<'_>,
    stratum: &Stratum,
    state: &mut Materialization,
    reader: &mut Reader<'_, '_>,
    selected: &BTreeSet<ScopeId>,
) -> Result<(), Halt> {
    let fault = Halt::Failed(Mismatch::Foreign);
    let weight = |scope: ScopeId| Weight::from(selected.contains(&scope));
    let mut batches = Vec::new();
    let mut rows = 0_u64;
    for &node in &stratum.nodes {
        let extent = state.extents.get(node);
        if extent.is_some_and(|extent| !extent.seeded) {
            let batch = reader.weigh(program, node, &weight)?;
            rows = rows.saturating_add(batch.len() as u64);
            batches.push((node, batch));
        }
    }
    reader.meter.reserve(rows.saturating_add(1))?;
    let mut spend = reader.spend();
    let mut first = state.facts.len() as u64;
    let mut taken = Vec::with_capacity(batches.len());
    for (node, batch) in &batches {
        let extent = state.extents.get(*node).ok_or(fault)?;
        let change = extent.base.change(batch).map_err(|_underflow| fault)?;
        let (run, entries) =
            commit::stated(state, *node, batch, &change.appeared, first, &mut spend)?;
        first = first.saturating_add(entries.len() as u64);
        taken.push((extent.rows.push(run, &mut spend)?, entries));
    }
    for ((node, batch), (push, entries)) in batches.iter().zip(taken) {
        let extent = state.extents.get_mut(*node).ok_or(fault)?;
        extent.base.apply(batch).map_err(|_underflow| fault)?;
        extent.seeded = true;
        extent.rows.install(push);
        state.facts.extend(entries.into_iter().map(Some));
    }
    state.commit = SETTLED;
    Ok(())
}

/// Takes the next commit of a stratum. The stratum ends when the commit
/// adds no fact, and after its first commit when no rule of the stratum
/// reads a relation of the stratum.
///
/// A rule that reads no relation of the stratum is applied once, after
/// the seed. Any other rule is applied once for each of its literals of
/// the stratum, with that literal as the one that reads the newest facts.
/// An application whose literal has no newest fact to read is left out for
/// one step, before any join. It could derive nothing, and the applications
/// that remain keep their order.
/// The facts of a commit are numbered by relation and then by row.
pub(crate) fn advance(
    stratum: &Stratum,
    lowered: &[Lowered],
    state: &mut Materialization,
    reader: &mut Reader<'_, '_>,
) -> Result<(), Halt> {
    let fault = Halt::Failed(Mismatch::Length);
    let commit = state.commit.checked_add(1).ok_or(fault)?;
    let mut parts = Vec::new();
    for (plan, lowered) in stratum.plans.iter().zip(lowered) {
        reader.meter.reserve(1)?;
        let once = plan.deltas.is_empty() && state.commit == SETTLED;
        let deltas = plan.deltas.iter().copied().map(Some);
        for delta in once.then_some(None).into_iter().chain(deltas) {
            if delta.is_some_and(|place| idle(state, plan, place)) {
                reader.meter.reserve(1)?;
                continue;
            }
            let solutions = derive(state, reader, plan, lowered, delta)?;
            let head = &lowered.head;
            parts.push(Part {
                plan,
                head,
                solutions,
            });
        }
    }
    let theory = reader.theory;
    let mut spend = reader.spend();
    let mut first = state.facts.len() as u64;
    let mut added = Vec::with_capacity(stratum.nodes.len());
    for &node in &stratum.nodes {
        let (run, entries) = commit::concluded(theory, state, node, &parts, first, &mut spend)?;
        first = first.saturating_add(entries.len() as u64);
        added.push((node, run, entries));
    }
    let grows = stratum.recursive && added.iter().any(|(_, run, _)| !run.is_empty());
    let mut taken = Vec::with_capacity(added.len());
    for (node, run, entries) in added {
        let extent = state.extents.get(node).ok_or(fault)?;
        let change = commit::take(&extent.rows, run, grows, &mut spend)?;
        taken.push((node, change, entries));
    }
    for (node, change, entries) in taken {
        let extent = state.extents.get_mut(node).ok_or(fault)?;
        change.install(&mut extent.rows);
        state.facts.extend(entries.into_iter().map(Some));
    }
    if grows {
        state.commit = commit;
    } else {
        state.stratum = state.stratum.saturating_add(1);
        state.commit = 0;
    }
    Ok(())
}

/// Whether the relation that a body literal reads gained no row in the last
/// commit.
fn idle(state: &Materialization, plan: &Plan, place: usize) -> bool {
    let source = plan.body.get(place).map(|subgoal| subgoal.source);
    let extent = source.and_then(|source| state.extents.get(source));
    extent.is_none_or(|extent| extent.rows.newest().is_empty())
}

/// The runs the body literal at `place` reads in one application of its
/// rule.
///
/// A literal of another stratum reads every run. In the application that
/// takes the literal at `delta` as the one that reads the newest facts,
/// that literal reads the newest run, the literals of the stratum before
/// it read every run, and those after it read the settled runs. Each way
/// the body holds that uses a newest fact is then read in exactly one
/// application.
fn window<'a>(
    state: &'a Materialization,
    subgoal: &Subgoal,
    place: usize,
    delta: Option<usize>,
) -> Vec<&'a Run> {
    let Some(extent) = state.extents.get(subgoal.source) else {
        return Vec::new();
    };
    match delta.map(|delta| place.cmp(&delta)) {
        Some(Ordering::Equal) if subgoal.inside => vec![extent.rows.newest()],
        Some(Ordering::Greater) if subgoal.inside => extent.rows.settled().iter().collect(),
        _ => extent.rows.runs().collect(),
    }
}

/// Applies a rule once: the ways its body holds. The application ends at
/// the first body literal that leaves no way for the body to hold.
fn derive(
    state: &Materialization,
    reader: &mut Reader<'_, '_>,
    plan: &Plan,
    lowered: &Lowered,
    delta: Option<usize>,
) -> Result<Solutions, Halt> {
    reader.meter.reserve(plan.width as u64)?;
    let mut solutions = Solutions::start(plan.width);
    for (place, (subgoal, pattern)) in plan.body.iter().zip(&lowered.body).enumerate() {
        if solutions.is_empty() {
            break;
        }
        reader.meter.reserve(1)?;
        let runs = window(state, subgoal, place, delta);
        solutions = solutions.extend(pattern, &runs, &mut reader.spend())?;
    }
    Ok(solutions)
}
