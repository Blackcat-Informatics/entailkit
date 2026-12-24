// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The seed and the commits of each stratum.
//!
//! A stratum is seeded with the rows its asserted claims state. Each later
//! commit runs every rule of the stratum over the facts the commit before
//! it added, and adds the facts those runs conclude. The state changes
//! only when a seed or a commit is applied whole: the steps of applying it
//! are reserved first, so a refused reservation leaves the state as the
//! step before left it.
//!
//! A commit reserves a step for each rule it reads, the binding of each
//! run, and a step for each body literal a run reads, before the rows and
//! the facts those literals read. Its work is therefore bounded by its
//! steps whatever the rules hold.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;
use core::ops::RangeInclusive;

use entailkit_evidence::{Mismatch, Unsupported};
use entailkit_ir::ScopeId;
use entailkit_relations::{Key, Slot, Weight, bind};
use entailkit_terms::TermId;

use crate::Halt;
use crate::program::{Plan, Program, Reader, Stratum, Subgoal};
use crate::state::{Materialization, Origin, SETTLED};

/// A way some first literals of a rule body hold: the values of the
/// variables bound so far and the fact each literal reads.
type Partial = (Vec<Option<TermId>>, Vec<usize>);

/// The arguments of the head of a rule and the substitution that gives
/// them.
type Concluded = (Box<[TermId]>, Box<[TermId]>);

/// The facts a commit adds, by relation and row. The first conclusion of a
/// row is kept.
type Pending = BTreeMap<(usize, Key), (Box<[TermId]>, Origin)>;

/// The stamps a body literal reads in one run of its rule.
type Window = RangeInclusive<u32>;

/// Takes the state to the end of its last stratum.
pub(crate) fn run(
    program: &Program<'_>,
    state: &mut Materialization,
    reader: &mut Reader<'_>,
    selected: &BTreeSet<ScopeId>,
) -> Result<(), Halt> {
    while let Some(stratum) = program.strata.get(state.stratum) {
        if state.commit == 0 {
            seed(program, stratum, state, reader, selected)?;
        } else {
            advance(stratum, state, reader)?;
        }
    }
    Ok(())
}

/// Reads the stated rows of each relation of a stratum that has none read
/// yet, and makes a fact of each.
fn seed(
    program: &Program<'_>,
    stratum: &Stratum,
    state: &mut Materialization,
    reader: &mut Reader<'_>,
    selected: &BTreeSet<ScopeId>,
) -> Result<(), Halt> {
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
    for (node, batch) in &batches {
        let change = state.support(*node, batch)?;
        state.state(*node, &change.appeared);
    }
    state.commit = SETTLED;
    Ok(())
}

/// Takes the next commit of a stratum. The stratum ends when the commit
/// adds no fact, and after its first commit when no rule of the stratum
/// reads a relation of the stratum.
///
/// A rule that reads no relation of the stratum runs once, after the seed.
/// Any other rule runs once for each of its literals of the stratum, with
/// that literal as the one that reads the newest facts.
fn advance(
    stratum: &Stratum,
    state: &mut Materialization,
    reader: &mut Reader<'_>,
) -> Result<(), Halt> {
    let fault = Halt::Failed(Mismatch::Length);
    let commit = state.commit.checked_add(1).ok_or(fault)?;
    let mut pending = Pending::new();
    for plan in &stratum.plans {
        reader.meter.reserve(1)?;
        if plan.deltas.is_empty() && state.commit == SETTLED {
            derive(state, reader, plan, None, &mut pending)?;
        }
        for &delta in &plan.deltas {
            derive(state, reader, plan, Some(delta), &mut pending)?;
        }
    }
    let size = |(row, _): &(Box<[TermId]>, Origin)| 1_u64.saturating_add(row.len() as u64);
    let steps = pending.values().map(size).fold(0, u64::saturating_add);
    reader.meter.reserve(steps)?;
    let grows = stratum.recursive && !pending.is_empty();
    for ((node, key), (row, origin)) in pending {
        state.add(node, key, row, origin, commit);
    }
    if grows {
        state.commit = commit;
    } else {
        state.stratum = state.stratum.saturating_add(1);
        state.commit = 0;
    }
    Ok(())
}

/// The stamps the body literal at `place` reads in one run of its rule
/// after the commit `newest`.
///
/// A literal of another stratum reads every fact. In the run that takes
/// the literal at `delta` as the one that reads the newest facts, that
/// literal reads the facts of the newest commit, the literals of the
/// stratum before it read every fact, and those after it read the facts
/// older than the newest commit. Each way the body holds that uses a
/// newest fact is then read in exactly one run.
fn window(subgoal: &Subgoal, place: usize, delta: Option<usize>, newest: u32) -> Window {
    match delta.map(|delta| place.cmp(&delta)) {
        Some(Ordering::Less) if subgoal.inside => 0..=newest,
        Some(Ordering::Equal) if subgoal.inside => newest..=newest,
        Some(Ordering::Greater) if subgoal.inside => 0..=newest.saturating_sub(1),
        _ => 0..=u32::MAX,
    }
}

/// Runs a rule once and collects the facts it concludes that its relation
/// does not hold. The run ends at the first body literal that leaves no
/// way for the body to hold.
fn derive(
    state: &Materialization,
    reader: &mut Reader<'_>,
    plan: &Plan,
    delta: Option<usize>,
    pending: &mut Pending,
) -> Result<(), Halt> {
    reader.meter.reserve(plan.width as u64)?;
    let mut partial: Vec<Partial> = vec![(vec![None; plan.width], Vec::new())];
    for (place, subgoal) in plan.body.iter().enumerate() {
        if partial.is_empty() {
            break;
        }
        reader.meter.reserve(1)?;
        let window = window(subgoal, place, delta, state.commit);
        partial = join(state, reader, &partial, subgoal, &window)?;
    }
    for (binding, premises) in partial {
        let (row, substitution) = conclude(reader, plan, &binding)?;
        reader
            .meter
            .reserve(1_u64.saturating_add(row.len() as u64))?;
        let key = reader.key(&row)?;
        let extent = state.extents.get(plan.head);
        if extent.is_some_and(|extent| extent.rows.get(&key).is_some()) {
            continue;
        }
        let origin = Origin::Rule {
            rule: plan.rule,
            substitution,
            premises: premises.into(),
        };
        pending.entry((plan.head, key)).or_insert((row, origin));
    }
    Ok(())
}

/// Extends each way the earlier literals hold by each fact the next
/// literal can read.
fn join(
    state: &Materialization,
    reader: &mut Reader<'_>,
    partial: &[Partial],
    subgoal: &Subgoal,
    window: &Window,
) -> Result<Vec<Partial>, Halt> {
    let mut extended = Vec::new();
    for (binding, premises) in partial {
        let extent = state.extents.get(subgoal.source);
        for (_, row, mark) in extent.into_iter().flat_map(|extent| extent.rows.rows()) {
            reader.meter.reserve(1)?;
            if !window.contains(&mark.stamp) {
                continue;
            }
            let read = (row.len() as u64).saturating_add(binding.len() as u64);
            reader.meter.reserve(read)?;
            let mut binding = binding.clone();
            if bind(&subgoal.pattern, row, &mut binding) {
                reader
                    .meter
                    .reserve(1_u64.saturating_add(premises.len() as u64))?;
                let mut premises = premises.clone();
                premises.push(mark.fact);
                extended.push((binding, premises));
            }
        }
    }
    Ok(extended)
}

/// The head of a rule and its substitution for one way its body holds.
fn conclude(
    reader: &mut Reader<'_>,
    plan: &Plan,
    binding: &[Option<TermId>],
) -> Result<Concluded, Halt> {
    let built = (plan.width as u64).saturating_add(plan.pattern.len() as u64);
    reader.meter.reserve(built.saturating_add(1))?;
    let mut substitution = Vec::with_capacity(plan.width);
    for (variable, value) in (0_u32..).zip(binding) {
        let Some(value) = *value else {
            let rule = plan.rule;
            return Err(Unsupported::Variable { rule, variable }.into());
        };
        substitution.push(value);
    }
    let mut arguments = Vec::with_capacity(plan.pattern.len());
    for (position, slot) in (0_u32..).zip(&plan.pattern) {
        let value = match *slot {
            Slot::Constant(term) => Some(term),
            Slot::Variable(variable) => usize::try_from(variable)
                .ok()
                .and_then(|at| substitution.get(at))
                .copied(),
        };
        let Some(value) = value else {
            let atom = plan.atom;
            return Err(Unsupported::Operand { atom, position }.into());
        };
        arguments.push(value);
    }
    Ok((arguments.into(), substitution.into()))
}
