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
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{Account, Digest, Quantity, Scratch, bytes_of, grow, lists_bytes};
use entailkit_evidence::{Derivation, Explanation, Mismatch, Step, Stop, Table, proof_size};
use entailkit_ir::ScopeId;
use entailkit_relations::{Run, lines};
use entailkit_terms::TermId;

use crate::Halt;
use crate::program::{Plan, Program, Reader, Stratum};
use crate::propose::{derivation, find, reached, terms};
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
/// the state holds it in. `goal` is its row. Each explanation is held as
/// memory at [`Explanation::memory`].
pub(crate) fn explain(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_, '_>,
    selected: &BTreeSet<ScopeId>,
    sides: &[usize],
    goal: &[u32],
) -> Result<Vec<Explanation>, Halt> {
    let listed = bytes_of::<(Vec<bool>, usize, Explanation)>(sides.len());
    reader.memory.hold(listed, reader.meter)?;
    let mut cones = Vec::with_capacity(sides.len());
    for &side in sides {
        cones.push(reached(program, reader, vec![side])?);
    }
    let stratum = single(program, reader, &cones)?;
    let (layers, found) = layered(program, state, reader, selected, &stratum, sides, goal)?;
    let mut explanations = Vec::with_capacity(sides.len());
    for (fact, cone) in found.into_iter().zip(&cones) {
        let derivation = derivation(program, &layers.facts, reader, selected, vec![fact])?;
        let (mark, held) = (reader.memory.held(), derivation.memory());
        let explanation = Explanation {
            identities: identities(reader, &derivation)?,
            derivation,
            levels: levels(&layers, reader, cone, layers.height(fact as u64))?,
        };
        let rest = explanation.memory().saturating_sub(held);
        reader.memory.keep(mark, rest, reader.meter);
        explanations.push(explanation);
    }
    reader.meter.release(Quantity::Facts, layers.facts.facts());
    let ends = bytes_of::<u64>(layers.ends.capacity());
    let kept = layers.facts.memory().saturating_add(ends);
    reader.meter.release(Quantity::Memory, kept);
    Ok(explanations)
}

/// The relations of some cone and their rules as one stratum, in which
/// every body literal reads a relation of the stratum. Each rule keeps its
/// place among the rules of its head. A rule costs a step, its width, the
/// length of its patterns and the number of its body literals.
fn single(
    program: &Program<'_>,
    reader: &mut Reader<'_, '_>,
    cones: &[Vec<bool>],
) -> Result<Stratum, Halt> {
    let inside = |node: usize| cones.iter().any(|cone| cone.get(node) == Some(&true));
    let listed = program.strata.iter().flat_map(|stratum| &stratum.plans);
    let mut plans = Vec::new();
    for plan in listed.filter(|plan| inside(plan.head)) {
        let body = plan.body.iter().map(|subgoal| subgoal.pattern.len());
        let length = plan.pattern.len() + body.sum::<usize>();
        let entries = length.saturating_add(plan.body.len());
        let copied = (plan.width as u64).saturating_add(entries as u64);
        reader.meter.reserve(copied.saturating_add(1))?;
        let deltas = bytes_of::<usize>(plan.body.len());
        let copy = plan.memory().saturating_add(deltas);
        reader.memory.hold(copy, reader.meter)?;
        reader.memory.grow(&mut plans, 1, reader.meter)?;
        let mut plan: Plan = plan.clone();
        plan.deltas = (0..plan.body.len()).collect();
        for subgoal in &mut plan.body {
            subgoal.inside = true;
        }
        plans.push(plan);
    }
    let number = program.nodes.len();
    reader
        .memory
        .hold(bytes_of::<usize>(number), reader.meter)?;
    let mut nodes = Vec::with_capacity(number);
    nodes.extend((0..number).filter(|&node| inside(node)));
    Ok(Stratum {
        nodes,
        plans,
        recursive: true,
    })
}

/// Evaluates the stratum up to the height at which every side holds the
/// question, and returns the fact of each.
fn layered(
    program: &Program<'_>,
    state: &Materialization,
    reader: &mut Reader<'_, '_>,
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
    let copy = bytes_of::<TermId>(dictionary.constants.len());
    let copy = copy + bytes_of::<u32>(dictionary.ranks.len());
    reader.meter.hold(Quantity::Memory, copy)?;
    facts.begin(&program.nodes, selected, dictionary.clone(), reader.meter)?;
    seed(program, stratum, &mut facts, reader, selected)?;
    let mut ends = Vec::new();
    grow(&mut ends, 1, reader.meter)?;
    ends.push(facts.facts.len() as u64);
    let listed = bytes_of::<(Option<usize>, usize)>(sides.len());
    reader.memory.hold(listed, reader.meter)?;
    let mut found: Vec<Option<usize>> = vec![None; sides.len()];
    loop {
        for (fact, &side) in found.iter_mut().zip(sides) {
            if fact.is_none() {
                *fact = find(&facts, reader, side, goal)?;
            }
        }
        if found.iter().all(Option::is_some) {
            let mut known = Vec::with_capacity(sides.len());
            known.extend(found.into_iter().flatten());
            return Ok((Layers { facts, ends }, known));
        }
        if facts.stratum > 0 {
            // No fact is left to add, and the state holds the question.
            return Err(Halt::Failed(Mismatch::Conclusion));
        }
        advance(stratum, &lowered, &mut facts, reader)?;
        grow(&mut ends, 1, reader.meter)?;
        ends.push(facts.facts.len() as u64);
    }
}

/// The identity of the claim or the rule each step uses.
fn identities(reader: &mut Reader<'_, '_>, derivation: &Derivation) -> Result<Box<[Digest]>, Halt> {
    let theory = reader.theory;
    let named = derivation.steps.len() as u64;
    reader.meter.reserve(named)?;
    reader.prove(named, named)?;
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
    let listed = bytes_of::<Digest>(derivation.steps.len());
    reader.memory.hold(listed, reader.meter)?;
    let mut named = Vec::with_capacity(derivation.steps.len());
    for step in &derivation.steps {
        named.push(identity(step).ok_or(Halt::Failed(Mismatch::Length))?);
    }
    Ok(named.into())
}

/// The levels that exclude a derivation lower than `height`: the facts of
/// each height below `height - 1` in the relations of a cone. The rows of a
/// level are in the order of the digests of their terms. A level, a
/// relation and a table cost a step each, besides the rows.
fn levels(
    layers: &Layers,
    reader: &mut Reader<'_, '_>,
    cone: &[bool],
    height: usize,
) -> Result<Box<[Box<[Table]>]>, Halt> {
    let number = height.saturating_sub(1);
    if number == 0 {
        return Ok(Box::default());
    }
    reader.meter.reserve(number as u64)?;
    reader.prove(number as u64, 0)?;
    // Each level is boxed, and its list then moves to a list of boxes.
    let listed = bytes_of::<(Vec<Table>, Box<[Table]>)>(number);
    reader.memory.hold(listed, reader.meter)?;
    let mut levels: Vec<Vec<Table>> = vec![Vec::new(); number];
    let related = layers.facts.nodes.iter().zip(&layers.facts.extents);
    for ((&(sign, relation), extent), _) in related.zip(cone).filter(|(_, inside)| **inside) {
        reader.meter.reserve(1)?;
        let mut held = Held::new();
        for run in extent.rows.runs() {
            sorted(
                layers,
                run,
                number,
                (&mut held, &mut reader.memory),
                reader.meter,
            )?;
        }
        reader.meter.reserve(held.len() as u64)?;
        reader.prove(held.len() as u64, 0)?;
        // A list that is boxed moves to a space of its own length.
        let tables = lists_bytes::<Table>(held.len(), held.len());
        let most = held.values().map(Vec::len).sum();
        let boxed = tables.saturating_add(bytes_of::<Box<[TermId]>>(most));
        reader.memory.hold(boxed, reader.meter)?;
        for (level, rows) in held {
            if let Some(level) = levels.get_mut(level) {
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

/// The rows of one relation by level. A level without a row has no entry.
type Held = BTreeMap<usize, Vec<Box<[TermId]>>>;

/// Adds the rows of a run to the levels of their facts. A row that is not
/// below `number` is left out. A row costs a step and one more for each term that
/// is kept, besides the pass over the run.
fn sorted<A>(
    layers: &Layers,
    run: &Run,
    number: usize,
    (held, memory): (&mut Held, &mut Scratch),
    account: &mut A,
) -> Result<(), Halt>
where
    A: Account<Stop = Stop> + ?Sized,
{
    let mut read = |row: &[u32], fact: u64, account: &mut A| -> Result<(), Halt> {
        account.spend(1)?;
        let level = layers.height(fact);
        if level >= number {
            return Ok(());
        }
        account.spend(row.len() as u64)?;
        let entries = 1_u64.saturating_add(row.len() as u64);
        account.hold(Quantity::ProofBytes, proof_size(entries, 0))?;
        if !held.contains_key(&level) {
            memory.enter::<(usize, Vec<Box<[TermId]>>), _>(held.len(), account)?;
        }
        memory.hold(bytes_of::<TermId>(row.len()), account)?;
        let rows = held.entry(level).or_default();
        memory.grow(rows, 1, account)?;
        rows.push(terms(&layers.facts, row).ok_or(Halt::Failed(Mismatch::Foreign))?);
        Ok(())
    };
    run.each(&mut read, account)
}
