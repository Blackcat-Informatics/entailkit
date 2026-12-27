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
use alloc::vec::Vec;
use core::cmp::Ordering;

use entailkit_core::{Account, Quantity, Scratch, bytes_of, grow, listed};
use entailkit_evidence::{Mismatch, Stop};
use entailkit_ir::ScopeId;
use entailkit_relations::{Batch, Relation, Run, Slot, Solutions, Weight};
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
    let listed = bytes_of::<Lowered>(plans.len());
    reader.memory.hold(listed, reader.meter)?;
    let mut rules = Vec::with_capacity(plans.len());
    for plan in plans {
        let listed = bytes_of::<Vec<Slot<u32>>>(plan.body.len());
        reader.memory.hold(listed, reader.meter)?;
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
    let size = bytes_of::<Slot<u32>>(pattern.len());
    reader.memory.hold(size, reader.meter)?;
    let read = |slot| id(slot).ok_or(Halt::Failed(Mismatch::Foreign));
    listed(pattern.iter().map(read))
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
    let mut scratch = Scratch::default();
    let mut batches = Vec::new();
    let mut rows = 0_u64;
    for &node in &stratum.nodes {
        let extent = state.extents.get(node);
        if extent.is_some_and(|extent| !extent.seeded) {
            let batch = reader.weigh(program, node, &weight)?;
            rows = rows.saturating_add(batch.len() as u64);
            scratch.grow(&mut batches, 1, reader.meter)?;
            batches.push((node, batch));
        }
    }
    reader.meter.reserve(rows.saturating_add(1))?;
    let account = &mut *reader.meter;
    let mut first = state.facts.len() as u64;
    let (mut taken, mut added) = (Vec::new(), 0_usize);
    scratch.grow(&mut taken, batches.len(), account)?;
    for (node, batch) in &batches {
        let extent = state.extents.get(*node).ok_or(fault)?;
        scratch.hold(batch.changing(), account)?;
        stating(&extent.base, batch, account)?;
        let change = extent.base.change(batch).map_err(|_underflow| fault)?;
        let (run, entries) = commit::stated(state, *node, batch, &change.appeared, first, account)?;
        first = first.saturating_add(entries.len() as u64);
        added = added.saturating_add(entries.len());
        taken.push((extent.rows.push(run, account)?, entries));
    }
    grow(&mut state.facts, added, account)?;
    for ((node, batch), (push, entries)) in batches.into_iter().zip(taken) {
        let extent = state.extents.get_mut(node).ok_or(fault)?;
        state_rows(&mut extent.base, batch, account).ok_or(fault)?;
        extent.seeded = true;
        extent.rows.install(push, account);
        state.record(entries, account);
    }
    scratch.end(account);
    state.commit = SETTLED;
    Ok(())
}

/// Holds the memory that the stated rows of a relation can take beyond what
/// they have once a batch is applied.
pub(crate) fn stating<A: Account + ?Sized>(
    base: &Relation<u64>,
    batch: &Batch,
    account: &mut A,
) -> Result<(), A::Stop> {
    let more = base.moved(batch).saturating_sub(base.memory());
    account.hold(Quantity::Memory, more)
}

/// Applies a batch to the stated rows of a relation. Gives back what
/// [`stating`] held beyond their memory, and the memory of the batch.
/// Returns `None` for a batch that withdraws what no row holds.
pub(crate) fn state_rows<A: Account + ?Sized>(
    base: &mut Relation<u64>,
    batch: Batch,
    account: &mut A,
) -> Option<()> {
    let most = base.moved(&batch).max(base.memory());
    let read = batch.memory();
    base.apply(&batch).ok()?;
    drop(batch);
    account.release(Quantity::Memory, most.saturating_sub(base.memory()));
    account.release(Quantity::Memory, read);
    Some(())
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
    let mut scratch = Scratch::default();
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
            scratch.grow(&mut parts, 1, reader.meter)?;
            parts.push(Part {
                plan,
                head,
                solutions,
            });
        }
    }
    let theory = reader.theory;
    let account = &mut *reader.meter;
    let mut first = state.facts.len() as u64;
    let (mut added, mut taken) = (Vec::new(), Vec::new());
    scratch.grow(&mut added, stratum.nodes.len(), account)?;
    scratch.grow(&mut taken, stratum.nodes.len(), account)?;
    for &node in &stratum.nodes {
        let (run, entries) = commit::concluded(theory, state, node, &parts, first, account)?;
        first = first.saturating_add(entries.len() as u64);
        added.push((node, run, entries));
    }
    let read = parts.iter();
    let read = read.fold(0, |sum, part| sum + part.solutions.memory());
    account.release(Quantity::Memory, read);
    drop(parts);
    let grows = stratum.recursive && added.iter().any(|(_, run, _)| !run.is_empty());
    let new = added.iter().map(|(_, _, entries)| entries.len()).sum();
    for (node, run, entries) in added {
        let extent = state.extents.get(node).ok_or(fault)?;
        let change = commit::take(&extent.rows, run, grows, account)?;
        taken.push((node, change, entries));
    }
    grow(&mut state.facts, new, account)?;
    for (node, change, entries) in taken {
        let extent = state.extents.get_mut(node).ok_or(fault)?;
        change.install(&mut extent.rows, account);
        state.record(entries, account);
    }
    scratch.end(account);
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

/// Lists the runs the body literal at `place` reads in one application of
/// its rule.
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
    runs: &mut Vec<&'a Run>,
) {
    runs.clear();
    let Some(extent) = state.extents.get(subgoal.source) else {
        return;
    };
    match delta.map(|delta| place.cmp(&delta)) {
        Some(Ordering::Equal) if subgoal.inside => runs.push(extent.rows.newest()),
        Some(Ordering::Greater) if subgoal.inside => runs.extend(extent.rows.settled()),
        _ => runs.extend(extent.rows.runs()),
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
    let sources = plan
        .body
        .iter()
        .filter_map(|subgoal| state.extents.get(subgoal.source));
    let most = sources.map(|extent| extent.rows.settled().len()).max();
    let most = most.unwrap_or(0).saturating_add(1);
    let mut scratch = Scratch::default();
    scratch.hold(bytes_of::<&Run>(most), reader.meter)?;
    let mut runs = Vec::with_capacity(most);
    let mut solutions = Solutions::start(plan.width, reader.meter)?;
    for (place, (subgoal, pattern)) in plan.body.iter().zip(&lowered.body).enumerate() {
        if solutions.is_empty() {
            break;
        }
        reader.meter.reserve(1)?;
        window(state, subgoal, place, delta, &mut runs);
        solutions = extended(&solutions, pattern, &runs, reader.meter)?;
    }
    scratch.end(reader.meter);
    Ok(solutions)
}

/// Extends some solutions by the rows that a pattern reads, and gives back
/// the memory of the solutions it extends.
pub(crate) fn extended<A>(
    solutions: &Solutions,
    pattern: &[Slot<u32>],
    runs: &[&Run],
    account: &mut A,
) -> Result<Solutions, Stop>
where
    A: Account<Stop = Stop> + ?Sized,
{
    let next = solutions.extend(pattern, runs, account)?;
    account.release(Quantity::Memory, solutions.memory());
    Ok(next)
}
