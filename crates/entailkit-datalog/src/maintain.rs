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
//!
//! The move is computed whole from the state as it is and then applied,
//! so a refused reservation leaves the state as the call found it.

use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{Account, Quantity, Scratch, bytes_of, gather_bytes, grow};
use entailkit_evidence::{Charge, Mismatch, Stop};
use entailkit_ir::ScopeId;
use entailkit_relations::{Batch, Change, Run, Weight, merged};

use crate::Halt;
use crate::commit;
use crate::program::{Program, Reader};
use crate::rounds::{state_rows, stating};
use crate::state::{Entry, Materialization, Origin, rests_on, selection};

/// What a change of the stated rows does to the facts.
struct Loss {
    /// Whether each recorded fact is removed.
    gone: Vec<bool>,
    /// The facts that lose their derivation and stay as stated facts.
    restated: Vec<usize>,
    /// The number of facts each relation loses.
    lost: Vec<u64>,
}

/// What a move does to the facts and the runs of the relations.
struct Move {
    loss: Loss,
    /// The stated facts the move adds, in the order of their numbers.
    entries: Vec<Entry>,
    /// The one run of each relation the move rewrites.
    runs: Vec<(usize, Run)>,
    /// The lowest stratum whose stated rows change.
    lowest: usize,
}

/// Moves a state to another selection of scopes.
///
/// Before the state changes, the move reserves two steps for each stated
/// row that changes its weight, three for each recorded fact and one for
/// each premise a fact names, and spends the work of the runs it builds.
pub(crate) fn rebase(
    program: &Program<'_>,
    state: &mut Materialization,
    reader: &mut Reader<'_, '_>,
    selected: &BTreeSet<ScopeId>,
) -> Result<(), Halt> {
    let fault = Halt::Failed(Mismatch::Foreign);
    let scopes = (state.selection.len() as u64).saturating_add(selected.len() as u64);
    reader.meter.reserve(scopes)?;
    if state.selection.iter().eq(selected) {
        return Ok(());
    }
    reader.meter.attribute(Charge::Maintenance);
    let mut scratch = Scratch::default();
    let known = gather_bytes::<ScopeId>(state.selection.len());
    let listed = bytes_of::<(Option<Batch>, Option<Change>, (usize, Run), u64)>;
    scratch.hold(known + listed(program.nodes.len()), reader.meter)?;
    let chosen = bytes_of::<ScopeId>(selected.len());
    reader.meter.hold(Quantity::Memory, chosen)?;
    let held: BTreeSet<ScopeId> = state.selection.iter().copied().collect();
    let weight = |scope: ScopeId| {
        Weight::from(selected.contains(&scope)) - Weight::from(held.contains(&scope))
    };
    let mut batches: Vec<Option<Batch>> = Vec::with_capacity(program.nodes.len());
    let mut rows = 0_u64;
    for (node, extent) in state.extents.iter().enumerate() {
        batches.push(if extent.seeded {
            let batch = reader.weigh(program, node, &weight)?;
            rows = rows.saturating_add(batch.len() as u64);
            Some(batch)
        } else {
            None
        });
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
    let mut changes: Vec<Option<Change>> = Vec::with_capacity(batches.len());
    let mut lowest: Option<usize> = None;
    for ((node, batch), extent) in batches.iter().enumerate().zip(&state.extents) {
        let Some(batch) = batch else {
            changes.push(None);
            continue;
        };
        scratch.hold(batch.changing(), reader.meter)?;
        stating(&extent.base, batch, reader.meter)?;
        let change = extent.base.change(batch).map_err(|_underflow| fault)?;
        if !(change.appeared.is_empty() && change.vanished.is_empty()) {
            let home = program.home.get(node).copied().unwrap_or(0);
            lowest = Some(lowest.map_or(home, |low| low.min(home)));
        }
        changes.push(Some(change));
    }
    let moved = match lowest {
        Some(lowest) => {
            let read = (&batches[..], &changes[..]);
            let moved = plan(program, state, reader, read, lowest, &mut scratch)?;
            grow(&mut state.facts, moved.entries.len(), reader.meter)?;
            Some(moved)
        }
        None => None,
    };
    for (batch, extent) in batches.into_iter().zip(&mut state.extents) {
        if let Some(batch) = batch {
            state_rows(&mut extent.base, batch, reader.meter).ok_or(fault)?;
        }
    }
    if let Some(moved) = moved {
        let lost = moved.loss.lost.iter().sum();
        install(state, moved, reader.meter);
        reader.meter.release(Quantity::Facts, lost);
    }
    let left = bytes_of::<ScopeId>(state.selection.capacity());
    state.selection = selection(selected);
    reader.meter.release(Quantity::Memory, left);
    scratch.end(reader.meter);
    reader.meter.applied();
    Ok(())
}

/// Computes what a change of the stated rows does and changes nothing.
///
/// A relation of a stratum from the lowest changed one on gets one run:
/// the rows it keeps and the stated rows it gains. The first commit of
/// each of those strata then reads every row the stratum kept as new. A
/// relation that loses no fact, gains no row and has no settled run is
/// left as it is.
fn plan(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_, '_>,
    (batches, changes): (&[Option<Batch>], &[Option<Change>]),
    lowest: usize,
    scratch: &mut Scratch,
) -> Result<Move, Halt> {
    let account = &mut *reader.meter;
    let loss = retract(state, changes, scratch, account)?;
    let mut first = state.facts.len() as u64;
    let mut entries = Vec::new();
    let mut runs = Vec::with_capacity(batches.len());
    let moves = batches.iter().zip(changes).zip(&state.extents).enumerate();
    for (node, ((batch, change), extent)) in moves {
        let (Some(batch), Some(change)) = (batch, change) else {
            continue;
        };
        if program.home.get(node).is_none_or(|&home| home < lowest) {
            continue;
        }
        let (fresh, added) = commit::stated(state, node, batch, &change.appeared, first, account)?;
        first = first.saturating_add(added.len() as u64);
        grow(&mut entries, added.len(), account)?;
        let listed = bytes_of::<Entry>(added.capacity());
        entries.extend(added);
        account.release(Quantity::Memory, listed);
        let whole = loss.lost.get(node) == Some(&0);
        if whole && fresh.is_empty() && extent.rows.settled().is_empty() {
            continue;
        }
        let mut sources = commit::runs(&extent.rows, scratch, account)?;
        sources.push(&fresh);
        let mut stays = |fact: u64| {
            let place = usize::try_from(fact).ok();
            place.and_then(|at| loss.gone.get(at)) != Some(&true)
        };
        runs.push((node, merged(&sources, &mut stays, account)?));
        account.release(Quantity::Memory, fresh.memory());
    }
    Ok(Move {
        loss,
        entries,
        runs,
        lowest,
    })
}

/// Finds every fact whose justification no longer stands once the batches
/// are applied.
///
/// A fact is recorded after the facts it rests on, so one pass in that
/// order finds every fact that rests on a removed one. A fact that loses
/// its justification and whose row a claim in force states becomes a
/// stated fact and stays.
///
/// The record of the losses is held as memory in `scratch`.
fn retract<A>(
    state: &Materialization,
    changes: &[Option<Change>],
    scratch: &mut Scratch,
    account: &mut A,
) -> Result<Loss, Stop>
where
    A: Account<Stop = Stop> + ?Sized,
{
    scratch.hold(bytes_of::<bool>(state.facts.len()), account)?;
    let mut loss = Loss {
        gone: vec![false; state.facts.len()],
        restated: Vec::new(),
        lost: vec![0; state.extents.len()],
    };
    for (fact, entry) in state.facts.iter().enumerate() {
        let Some(entry) = entry else {
            continue;
        };
        let stated = stated(state, changes, entry);
        let stays = |premise: &usize| loss.gone.get(*premise) == Some(&false);
        let stands = match &entry.origin {
            Origin::Stated => stated,
            Origin::Rule { premises, .. } => premises.iter().all(stays),
            Origin::Given(_) => true,
        };
        if stands {
            continue;
        }
        if stated {
            scratch.grow(&mut loss.restated, 1, account)?;
            loss.restated.push(fact);
            continue;
        }
        if let Some(flag) = loss.gone.get_mut(fact) {
            *flag = true;
        }
        if let Some(count) = loss.lost.get_mut(entry.node) {
            *count += 1;
        }
    }
    Ok(loss)
}

/// Whether a claim in force states the row of a fact once the batches are
/// applied.
fn stated(state: &Materialization, changes: &[Option<Change>], entry: &Entry) -> bool {
    let extent = state.extents.get(entry.node);
    let held = extent.is_some_and(|extent| extent.base.get(&entry.key).is_some());
    let Some(Some(change)) = changes.get(entry.node) else {
        return held;
    };
    let appears = change.appeared.binary_search(&entry.key).is_ok();
    appears || (held && change.vanished.binary_search(&entry.key).is_err())
}

/// Applies a computed move, and takes the rounds back to the lowest
/// changed stratum when they had reached it.
fn install<A: Account + ?Sized>(state: &mut Materialization, moved: Move, account: &mut A) {
    let mut freed = 0_u64;
    for fact in moved.loss.restated {
        if let Some(Some(entry)) = state.facts.get_mut(fact) {
            freed = freed.saturating_add(entry.origin.boxed());
            entry.origin = Origin::Stated;
        }
    }
    for (slot, gone) in state.facts.iter_mut().zip(moved.loss.gone) {
        if gone {
            freed = freed.saturating_add(slot.as_ref().map_or(0, Entry::boxed));
            *slot = None;
        }
    }
    state.boxed = state.boxed.saturating_sub(freed);
    account.release(Quantity::Memory, freed);
    state.record(moved.entries, account);
    debug_assert_eq!(
        state.boxed,
        state.facts.iter().flatten().map(Entry::boxed).sum::<u64>(),
        "each fact adds what it boxes once"
    );
    for (node, run) in moved.runs {
        if let Some(extent) = state.extents.get_mut(node) {
            extent.rows.replace(run, account);
        }
    }
    if moved.lowest <= state.stratum {
        state.stratum = moved.lowest;
        state.commit = 0;
    }
}
