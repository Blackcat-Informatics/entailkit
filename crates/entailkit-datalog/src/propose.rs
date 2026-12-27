// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Evidence about the question, read from a state at its least model.

use alloc::boxed::Box;
use alloc::collections::btree_map::Entry as Slot;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{Account, Quantity};
use entailkit_evidence::{
    Body, Closure, Derivation, Interpretation, Meter, Mismatch, Step, Stop, Table, proof_size,
};
use entailkit_ir::ScopeId;
use entailkit_relations::{Relation, Run, Seek, Weight};
use entailkit_terms::TermId;

use crate::heights;
use crate::program::{Program, Reader, listed};
use crate::state::{Entry, Materialization, Origin, rests_on};
use crate::{Halt, Proofs};

/// For each relation read so far, the first claim in force that states
/// each of its rows.
pub(crate) type Witnesses = BTreeMap<usize, Relation<u32>>;

/// Proposes the derivation asked for, for each sign the question follows
/// with, positive first, and then one interpretation when it does not
/// follow with some sign.
pub(crate) fn propose(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_, '_>,
    selected: &BTreeSet<ScopeId>,
    goal: &[TermId],
    proofs: Proofs,
) -> Result<Vec<Body>, Halt> {
    let mut proposals = Vec::new();
    let mut lowest = Vec::new();
    let mut open = Vec::new();
    reader.meter.reserve(goal.len() as u64)?;
    let id = |&term: &TermId| state.dictionary.id(term);
    let goal: Option<Vec<u32>> = goal.iter().map(id).collect();
    for &side in &program.sides {
        let fact = match &goal {
            Some(goal) => find(state, reader, side, goal)?,
            None => None,
        };
        match (fact, proofs) {
            (Some(fact), Proofs::Kept) => {
                reader.prove(0, 1)?;
                let steps = derivation(program, state, reader, selected, vec![fact])?;
                proposals.push(Body::Derivation(steps));
            }
            (Some(_), Proofs::LeastHeight) => lowest.push(side),
            (None, _) => open.push(side),
        }
    }
    if let (false, Some(goal)) = (lowest.is_empty(), &goal) {
        reader.prove(0, lowest.len() as u64)?;
        let found = heights::explain(program, state, reader, selected, &lowest, goal)?;
        proposals.extend(found.into_iter().map(Body::Explanation));
    }
    if !open.is_empty() {
        let reached = reached(program, reader, open)?;
        reader.prove(0, 1)?;
        let tables = interpretation(program, state, reader, &reached)?;
        proposals.push(Body::Interpretation(tables));
    }
    Ok(proposals)
}

/// Proposes every row of the relations that the support of the root
/// relation depends on, with one derivation that concludes each of them.
/// Finding those facts takes a step for each recorded fact.
pub(crate) fn closure(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_, '_>,
    selected: &BTreeSet<ScopeId>,
) -> Result<Closure, Halt> {
    reader.prove(0, 1)?;
    let [support, _] = program.sides;
    let reached = reached(program, reader, vec![support])?;
    let interpretation = interpretation(program, state, reader, &reached)?;
    reader.meter.reserve(state.facts.len() as u64)?;
    let held = |entry: &Entry| reached.get(entry.node) == Some(&true);
    let facts = state.facts.iter().enumerate();
    let facts = facts.filter(|(_, entry)| entry.as_ref().is_some_and(held));
    let facts = facts.map(|(fact, _)| fact).collect();
    Ok(Closure {
        snapshot: reader.theory.snapshot(),
        interpretation,
        derivation: derivation(program, state, reader, selected, facts)?,
    })
}

/// The fact of a row of one relation, or `None` when the relation does not
/// hold the row. A term that has no id is in no row, so a question about
/// such a term follows with no sign.
pub(crate) fn find(
    state: &Materialization,
    reader: &mut Reader<'_, '_>,
    side: usize,
    row: &[u32],
) -> Result<Option<usize>, Halt> {
    let fault = Halt::Failed(Mismatch::Length);
    let account = &mut *reader.meter;
    let extent = state.extents.get(side);
    let runs = extent.into_iter().flat_map(|extent| extent.rows.runs());
    for run in runs.filter(|run| run.arity() == row.len()) {
        let mut seek = Seek::new(run);
        let (low, high) = seek.range(row, account)?;
        if low < high {
            let fact = seek.note(low, account)?;
            let fact = fact.and_then(|fact| usize::try_from(fact).ok());
            return fact.ok_or(fault).map(Some);
        }
    }
    Ok(None)
}

/// The derivation of some facts: those facts and every fact they rest on
/// in the order they were recorded, renumbered from zero. The derivation of
/// one fact ends with it.
pub(crate) fn derivation(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_, '_>,
    selected: &BTreeSet<ScopeId>,
    mut pending: Vec<usize>,
) -> Result<Derivation, Halt> {
    let fault = Halt::Failed(Mismatch::Length);
    let mut needed: BTreeSet<usize> = pending.iter().copied().collect();
    while let Some(fact) = pending.pop() {
        let entry = state.facts.get(fact).and_then(Option::as_ref);
        let premises = entry.map_or(&[][..], rests_on);
        reader
            .meter
            .reserve(1_u64.saturating_add(premises.len() as u64))?;
        for &premise in premises {
            if needed.insert(premise) {
                pending.push(premise);
            }
        }
    }
    let mut witnesses = Witnesses::new();
    let mut places = BTreeMap::new();
    let mut steps = Vec::with_capacity(needed.len());
    for (place, &fact) in needed.iter().enumerate() {
        let place = u32::try_from(place).map_err(|_overflow| fault)?;
        places.insert(fact, place);
        let entry = state
            .facts
            .get(fact)
            .and_then(Option::as_ref)
            .ok_or(fault)?;
        steps.push(match &entry.origin {
            Origin::Rule {
                rule,
                substitution,
                premises,
            } => {
                let copied = (substitution.len() as u64).saturating_add(premises.len() as u64);
                reader.meter.reserve(copied.saturating_add(1))?;
                reader.prove(copied.saturating_add(1), 0)?;
                let earlier = |premise: &usize| places.get(premise).copied();
                let constant = |&id: &u32| state.dictionary.constant(id);
                let terms: Option<_> = substitution.iter().map(constant).collect();
                Step::Rule {
                    rule: *rule,
                    substitution: terms.ok_or(fault)?,
                    premises: premises.iter().filter_map(earlier).collect(),
                }
            }
            Origin::Stated => {
                reader.meter.reserve(1)?;
                reader.prove(1, 0)?;
                Step::Claim(witness(program, reader, selected, &mut witnesses, entry)?)
            }
            // A derivation has no step for a row that rests on nothing here.
            Origin::Given(_) => return Err(fault),
        });
    }
    forget(witnesses, reader.meter);
    Ok(Derivation {
        steps: steps.into(),
    })
}

/// Gives back the memory of the claims that [`witness`] listed.
pub(crate) fn forget(witnesses: Witnesses, account: &mut dyn Meter) {
    let held = witnesses.values().fold(0, |sum, held| sum + held.memory());
    drop(witnesses);
    account.release(Quantity::Memory, held);
}

/// The position of the first claim in force that states the row of a
/// stated fact. The claims about its relation stay listed in `witnesses`,
/// held as memory.
pub(crate) fn witness(
    program: &Program<'_>,
    reader: &mut Reader<'_, '_>,
    selected: &BTreeSet<ScopeId>,
    witnesses: &mut Witnesses,
    entry: &Entry,
) -> Result<u32, Halt> {
    let first = match witnesses.entry(entry.node) {
        Slot::Occupied(slot) => slot.into_mut(),
        Slot::Vacant(slot) => {
            let weight = |scope: ScopeId| Weight::from(selected.contains(&scope));
            let read = reader.stating(program, entry.node, &weight)?;
            let arity = read.first().map_or(0, |(_, _, key, _)| key.len());
            let most = Relation::<u32>::most(read.len(), arity);
            reader.meter.hold(Quantity::Memory, most)?;
            let listed = listed(&read);
            let mut first = Relation::new();
            for (position, _, key, row) in read {
                first.insert(key, row, position);
            }
            let spare = most.saturating_sub(first.memory());
            reader
                .meter
                .release(Quantity::Memory, listed.saturating_add(spare));
            slot.insert(first)
        }
    };
    let stated = first.get(&entry.key).map(|(_, &position)| position);
    stated.ok_or(Halt::Failed(Mismatch::Foreign))
}

/// The rows of every marked signed relation.
fn interpretation(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_, '_>,
    reached: &[bool],
) -> Result<Interpretation, Halt> {
    let mut tables = Vec::new();
    for ((&(sign, relation), extent), _) in program
        .nodes
        .iter()
        .zip(&state.extents)
        .zip(reached)
        .filter(|(_, flag)| **flag)
    {
        reader.meter.reserve(1)?;
        reader.prove(1, 0)?;
        let run = extent.rows.sole().ok_or(Halt::Failed(Mismatch::Length))?;
        let rows = table(state, run, reader.meter)?;
        tables.push(Table {
            sign,
            relation,
            rows: rows.into(),
        });
    }
    Ok(Interpretation {
        tables: tables.into(),
    })
}

/// Marks each signed relation that some relation of a list depends on, and
/// those of the list.
pub(crate) fn reached(
    program: &Program<'_>,
    reader: &mut Reader<'_, '_>,
    mut pending: Vec<usize>,
) -> Result<Vec<bool>, Halt> {
    let mut reached = vec![false; program.nodes.len()];
    while let Some(node) = pending.pop() {
        reader.meter.reserve(1)?;
        if let Some(flag) = reached.get_mut(node)
            && !*flag
        {
            *flag = true;
            pending.extend(program.reads.get(node).into_iter().flatten());
        }
    }
    Ok(reached)
}

/// The rows of a run as terms, in order. A row costs a step and one more
/// for each of its terms, besides the pass over the run.
fn table<A>(state: &Materialization, run: &Run, account: &mut A) -> Result<Vec<Box<[TermId]>>, Halt>
where
    A: Account<Stop = Stop> + ?Sized,
{
    let fault = Halt::Failed(Mismatch::Foreign);
    let mut rows = Vec::new();
    let mut read = |row: &[u32], _: u64, account: &mut A| -> Result<(), Halt> {
        let entries = 1_u64.saturating_add(row.len() as u64);
        account.spend(entries)?;
        account.hold(Quantity::ProofBytes, proof_size(entries, 0))?;
        let constant = |&id: &u32| state.dictionary.constant(id);
        let terms: Option<Box<[TermId]>> = row.iter().map(constant).collect();
        rows.push(terms.ok_or(fault)?);
        Ok(())
    };
    run.each(&mut read, account)?;
    Ok(rows)
}
