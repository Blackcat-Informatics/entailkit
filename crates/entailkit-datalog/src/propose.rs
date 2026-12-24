// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Evidence about the question, read from a state at its least model.

use alloc::collections::btree_map::Entry as Slot;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_evidence::{Body, Derivation, Interpretation, Mismatch, Step, Table};
use entailkit_ir::ScopeId;
use entailkit_relations::{Relation, Weight};

use crate::Halt;
use crate::program::{Program, Reader};
use crate::state::{Entry, Materialization, Origin, rests_on};

/// For each relation read so far, the first claim in force that states
/// each of its rows.
type Witnesses = BTreeMap<usize, Relation<u32>>;

/// Proposes a derivation for each sign the question follows with, positive
/// first, and then one interpretation when it does not follow with some
/// sign.
pub(crate) fn propose(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_>,
    selected: &BTreeSet<ScopeId>,
) -> Result<Vec<Body>, Halt> {
    let mut proposals = Vec::new();
    let mut open = Vec::new();
    for &side in &program.sides {
        let extent = state.extents.get(side);
        match extent.and_then(|extent| extent.rows.get(&program.goal)) {
            Some((_, mark)) => {
                let steps = derivation(program, state, reader, selected, mark.fact)?;
                proposals.push(Body::Derivation(steps));
            }
            None => open.push(side),
        }
    }
    if !open.is_empty() {
        let tables = interpretation(program, state, reader, open)?;
        proposals.push(Body::Interpretation(tables));
    }
    Ok(proposals)
}

/// The derivation of one fact: the facts it rests on in the order they
/// were recorded, renumbered from zero.
fn derivation(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_>,
    selected: &BTreeSet<ScopeId>,
    target: usize,
) -> Result<Derivation, Halt> {
    let fault = Halt::Failed(Mismatch::Length);
    let mut needed = BTreeSet::from([target]);
    let mut pending = vec![target];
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
                let earlier = |premise: &usize| places.get(premise).copied();
                Step::Rule {
                    rule: *rule,
                    substitution: substitution.clone(),
                    premises: premises.iter().filter_map(earlier).collect(),
                }
            }
            Origin::Stated => {
                reader.meter.reserve(1)?;
                Step::Claim(witness(program, reader, selected, &mut witnesses, entry)?)
            }
        });
    }
    Ok(Derivation {
        steps: steps.into(),
    })
}

/// The position of the first claim in force that states the row of a
/// stated fact.
fn witness(
    program: &Program<'_>,
    reader: &mut Reader<'_>,
    selected: &BTreeSet<ScopeId>,
    witnesses: &mut Witnesses,
    entry: &Entry,
) -> Result<u32, Halt> {
    let first = match witnesses.entry(entry.node) {
        Slot::Occupied(slot) => slot.into_mut(),
        Slot::Vacant(slot) => {
            let weight = |scope: ScopeId| Weight::from(selected.contains(&scope));
            let mut first = Relation::new();
            for (position, _, key, row) in reader.stating(program, entry.node, &weight)? {
                first.insert(key, row, position);
            }
            slot.insert(first)
        }
    };
    let stated = first.get(&entry.key).map(|(_, &position)| position);
    stated.ok_or(Halt::Failed(Mismatch::Foreign))
}

/// The rows of every signed relation that some open sign of the question
/// depends on.
fn interpretation(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_>,
    mut pending: Vec<usize>,
) -> Result<Interpretation, Halt> {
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
    let mut tables = Vec::new();
    for ((&(sign, relation), extent), _) in program
        .nodes
        .iter()
        .zip(&state.extents)
        .zip(&reached)
        .filter(|(_, flag)| **flag)
    {
        reader.meter.reserve(1)?;
        let mut rows = Vec::new();
        for (_, row, _) in extent.rows.rows() {
            reader
                .meter
                .reserve(1_u64.saturating_add(row.len() as u64))?;
            rows.push(row.into());
        }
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
