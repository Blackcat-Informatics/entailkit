// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Maintenance of a state when the selected scopes change.
//!
//! An asserted claim is in force while its scope is selected. A scope that
//! leaves the selection withdraws its claims and a scope that joins adds
//! its claims, as one signed batch for each relation. A fact stays only
//! while its justification does: a stated fact while some claim in force
//! states its row, and a derived fact while every fact it rests on stays.
//! The rounds then run again from the lowest stratum whose stated rows
//! changed, so the state reaches the least model of the new selection.

use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_ir::ScopeId;
use entailkit_relations::Weight;

use crate::Halt;
use crate::program::{Program, Reader};
use crate::state::{Entry, Materialization, Origin, SETTLED, rests_on};

/// Moves a state to another selection of scopes. The steps of the move are
/// reserved before the state changes: two for each stated row that changes
/// its weight, three for each recorded fact and one for each premise a
/// fact names.
pub(crate) fn rebase(
    program: &Program<'_>,
    state: &mut Materialization,
    reader: &mut Reader<'_>,
    selected: &BTreeSet<ScopeId>,
) -> Result<(), Halt> {
    let scopes = (state.selection.len() as u64).saturating_add(selected.len() as u64);
    reader.meter.reserve(scopes)?;
    if state.selection.iter().eq(selected) {
        return Ok(());
    }
    let held: BTreeSet<ScopeId> = state.selection.iter().copied().collect();
    let weight = |scope: ScopeId| {
        Weight::from(selected.contains(&scope)) - Weight::from(held.contains(&scope))
    };
    let mut batches = Vec::new();
    let mut rows = 0_u64;
    for node in 0..program.nodes.len() {
        let extent = state.extents.get(node);
        if extent.is_some_and(|extent| extent.seeded) {
            let batch = reader.weigh(program, node, &weight)?;
            rows = rows.saturating_add(batch.len() as u64);
            batches.push((node, batch));
        }
    }
    let facts = state.facts.len() as u64;
    let passes = rows
        .saturating_mul(2)
        .saturating_add(facts.saturating_mul(3));
    reader.meter.reserve(passes)?;
    let named = |entry: &Entry| rests_on(entry).len() as u64;
    let recorded = state.facts.iter().flatten();
    reader
        .meter
        .reserve(recorded.map(named).fold(0, u64::saturating_add))?;
    let mut appeared = Vec::new();
    let mut lowest: Option<usize> = None;
    for (node, batch) in &batches {
        let change = state.support(*node, batch)?;
        if !(change.appeared.is_empty() && change.vanished.is_empty()) {
            let home = program.home.get(*node).copied().unwrap_or(0);
            lowest = Some(lowest.map_or(home, |low| low.min(home)));
        }
        appeared.push((*node, change.appeared));
    }
    if let Some(lowest) = lowest {
        retract(state);
        for (node, rows) in &appeared {
            state.state(*node, rows);
        }
        settle(program, state, lowest);
    }
    state.selection = selected.iter().copied().collect();
    Ok(())
}

/// Removes every fact whose justification no longer stands.
///
/// A fact is recorded after the facts it rests on, so one pass in that
/// order finds every fact that rests on a removed one. A fact that loses
/// its justification and whose row a claim in force states becomes a
/// stated fact and stays.
fn retract(state: &mut Materialization) {
    let mut gone = vec![false; state.facts.len()];
    for fact in 0..state.facts.len() {
        let Some(Some(entry)) = state.facts.get(fact) else {
            continue;
        };
        let extent = state.extents.get(entry.node);
        let stated = extent.is_some_and(|extent| extent.base.get(&entry.key).is_some());
        let stays = |premise: &usize| gone.get(*premise) == Some(&false);
        let stands = match &entry.origin {
            Origin::Stated => stated,
            Origin::Rule { premises, .. } => premises.iter().all(stays),
        };
        if stands {
            continue;
        }
        let slot = state.facts.get_mut(fact);
        if stated {
            if let Some(Some(entry)) = slot {
                entry.origin = Origin::Stated;
            }
        } else if let Some(entry) = slot.and_then(Option::take) {
            if let Some(extent) = state.extents.get_mut(entry.node) {
                extent.rows.remove(&entry.key);
            }
            if let Some(flag) = gone.get_mut(fact) {
                *flag = true;
            }
        }
    }
}

/// Gives every fact of the strata from `lowest` on the stamp of a seeded
/// fact, and takes the rounds back to that stratum when they had reached
/// it. The first commit of each of those strata then reads every fact the
/// stratum kept.
fn settle(program: &Program<'_>, state: &mut Materialization, lowest: usize) {
    for stratum in program.strata.iter().skip(lowest) {
        for &node in &stratum.nodes {
            let extent = state.extents.get_mut(node);
            for mark in extent
                .into_iter()
                .flat_map(|extent| extent.rows.annotations_mut())
            {
                mark.stamp = SETTLED;
            }
        }
    }
    if lowest <= state.stratum {
        state.stratum = lowest;
        state.commit = 0;
    }
}
