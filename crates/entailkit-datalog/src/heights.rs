// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Derivations of least height, with the levels that show it.
//!
//! The strata of an evaluation settle the lower relations before the
//! higher ones read them, so the commit that adds a fact says nothing
//! about its height. Here every relation the question depends on is in one
//! stratum. Its seed adds the stated facts, which have height zero, and
//! each commit applies every rule to the facts of all commits before it. A
//! fact is therefore added by the commit whose number is its least height.
//! The commits stop at the height of the question.
//!
//! This evaluation starts from the claims in force and has facts of its
//! own, which end with the call. It reads the constants of the state it is
//! given and none of its facts.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::Digest;
use entailkit_evidence::{Derivation, Explanation, Mismatch, Step, Table};
use entailkit_ir::ScopeId;
use entailkit_relations::{Run, lines};
use entailkit_terms::TermId;

use crate::Halt;
use crate::program::{Plan, Program, Reader, Stratum};
use crate::propose::{derivation, find, reached};
use crate::rounds::{advance, lower, seed};
use crate::state::Materialization;

/// Facts in the order of their least heights.
struct Layers {
    facts: Materialization,
    /// The number of facts of each height and the heights below it.
    ends: Vec<u64>,
}

impl Layers {
    /// The least height of a fact.
    fn height(&self, fact: u64) -> usize {
        self.ends.partition_point(|&end| end <= fact)
    }
}

/// Explains why the question holds in each of the relations `sides`, which
/// the state holds it in. `goal` is its row.
pub(crate) fn explain(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_>,
    selected: &BTreeSet<ScopeId>,
    sides: &[usize],
    goal: &[u32],
) -> Result<Vec<Explanation>, Halt> {
    let mut cones = Vec::with_capacity(sides.len());
    for &side in sides {
        cones.push(reached(program, reader, vec![side])?);
    }
    let stratum = single(program, reader, &cones)?;
    let (layers, found) = layered(program, state, reader, selected, &stratum, sides, goal)?;
    let mut explanations = Vec::with_capacity(sides.len());
    for (fact, cone) in found.into_iter().zip(&cones) {
        let derivation = derivation(program, &layers.facts, reader, selected, fact)?;
        explanations.push(Explanation {
            identities: identities(reader, &derivation)?,
            derivation,
            levels: levels(&layers, reader, cone, layers.height(fact as u64))?,
        });
    }
    Ok(explanations)
}

/// The relations of some cone and their rules as one stratum, in which
/// every body literal reads a relation of the stratum. Each rule keeps its
/// place among the rules of its head. A rule costs a step, its width and
/// the length of its patterns.
fn single(
    program: &Program<'_>,
    reader: &mut Reader<'_>,
    cones: &[Vec<bool>],
) -> Result<Stratum, Halt> {
    let inside = |node: usize| cones.iter().any(|cone| cone.get(node) == Some(&true));
    let listed = program.strata.iter().flat_map(|stratum| &stratum.plans);
    let mut plans = Vec::new();
    for plan in listed.filter(|plan| inside(plan.head)) {
        let body = plan.body.iter().map(|subgoal| subgoal.pattern.len());
        let length = plan.pattern.len() + body.sum::<usize>();
        let copied = (plan.width as u64).saturating_add(length as u64);
        reader.meter.reserve(copied.saturating_add(1))?;
        let mut plan: Plan = plan.clone();
        plan.deltas = (0..plan.body.len()).collect();
        for subgoal in &mut plan.body {
            subgoal.inside = true;
        }
        plans.push(plan);
    }
    Ok(Stratum {
        nodes: (0..program.nodes.len())
            .filter(|&node| inside(node))
            .collect(),
        plans,
        recursive: true,
    })
}

/// Evaluates the stratum up to the height at which every side holds the
/// question, and returns the fact of each.
fn layered(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_>,
    selected: &BTreeSet<ScopeId>,
    stratum: &Stratum,
    sides: &[usize],
    goal: &[u32],
) -> Result<(Layers, Vec<usize>), Halt> {
    let dictionary = &state.dictionary;
    let lowered = lower(&stratum.plans, dictionary, reader)?;
    let names = dictionary.constants.len() as u64;
    let copied = lines(4 * dictionary.ranks.len() as u64).saturating_add(names);
    reader.meter.reserve(copied)?;
    let mut facts = Materialization::default();
    facts.begin(&program.nodes, selected, dictionary.clone());
    seed(program, stratum, &mut facts, reader, selected)?;
    let mut ends = vec![facts.facts.len() as u64];
    let mut found: Vec<Option<usize>> = vec![None; sides.len()];
    loop {
        for (fact, &side) in found.iter_mut().zip(sides) {
            if fact.is_none() {
                *fact = find(&facts, reader, side, goal)?;
            }
        }
        if let Some(found) = found.iter().copied().collect() {
            return Ok((Layers { facts, ends }, found));
        }
        if facts.stratum > 0 {
            // No fact is left to add, and the state holds the question.
            return Err(Halt::Failed(Mismatch::Conclusion));
        }
        advance(stratum, &lowered, &mut facts, reader)?;
        ends.push(facts.facts.len() as u64);
    }
}

/// The identity of the claim or the rule each step uses.
fn identities(reader: &mut Reader<'_>, derivation: &Derivation) -> Result<Box<[Digest]>, Halt> {
    let theory = reader.theory;
    reader.meter.reserve(derivation.steps.len() as u64)?;
    let place = |position: u32| usize::try_from(position).ok();
    let identity = |step: &Step| match step {
        Step::Claim(claim) => {
            let claim = place(*claim).and_then(|at| theory.claims().get(at));
            claim.map(|claim| claim.identity)
        }
        Step::Rule { rule, .. } => {
            let rule = place(*rule).and_then(|at| theory.rules().get(at));
            rule.map(|rule| rule.identity)
        }
    };
    let named: Option<Box<[Digest]>> = derivation.steps.iter().map(identity).collect();
    named.ok_or(Halt::Failed(Mismatch::Length))
}

/// The levels that exclude a derivation lower than `height`: the facts of
/// each height below `height - 1` in the relations of a cone. The rows of a
/// level are in the order of the digests of their terms.
fn levels(
    layers: &Layers,
    reader: &mut Reader<'_>,
    cone: &[bool],
    height: usize,
) -> Result<Box<[Box<[Table]>]>, Halt> {
    let number = height.saturating_sub(1);
    let mut levels: Vec<Vec<Table>> = vec![Vec::new(); number];
    if number == 0 {
        return Ok(Box::default());
    }
    let related = layers.facts.nodes.iter().zip(&layers.facts.extents);
    for ((&(sign, relation), extent), _) in related.zip(cone).filter(|(_, inside)| **inside) {
        reader.meter.reserve(1)?;
        let mut rows: Vec<Vec<Box<[TermId]>>> = vec![Vec::new(); number];
        for run in extent.rows.runs() {
            sorted(layers, run, &mut rows, &mut reader.spend())?;
        }
        for (level, rows) in levels.iter_mut().zip(rows) {
            if !rows.is_empty() {
                level.push(Table {
                    sign,
                    relation,
                    rows: rows.into(),
                });
            }
        }
    }
    Ok(levels.into_iter().map(Vec::into_boxed_slice).collect())
}

/// Adds the rows of a run to the levels of their facts. A row above every
/// level is left out. A row costs a step and one more for each term that
/// is kept, besides the pass over the run.
fn sorted<S>(
    layers: &Layers,
    run: &Run,
    levels: &mut [Vec<Box<[TermId]>>],
    spend: &mut S,
) -> Result<(), Halt>
where
    S: FnMut(u64) -> Result<(), Halt>,
{
    let mut read = |row: &[u32], fact: u64, spend: &mut S| -> Result<(), Halt> {
        spend(1)?;
        let Some(level) = levels.get_mut(layers.height(fact)) else {
            return Ok(());
        };
        spend(row.len() as u64)?;
        let constant = |&id: &u32| layers.facts.dictionary.constant(id);
        let terms: Option<Box<[TermId]>> = row.iter().map(constant).collect();
        level.push(terms.ok_or(Halt::Failed(Mismatch::Foreign))?);
        Ok(())
    };
    run.each(&mut read, spend)
}
