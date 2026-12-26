// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The search for a termination certificate.
//!
//! The positions of the rules are the nodes of a graph. An edge leads from
//! each position a body reads a variable at to each position its head
//! holds the variable at, and from each position a head writes to each
//! compatible position a body reads. A creating edge leads from each
//! position of a variable that body and head share to each position of an
//! existential variable of the head. The rules are weakly acyclic when no
//! cycle has a creating edge, and the rank of a position is then the
//! greatest number of creating edges on a path to it.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::Digest;
use entailkit_datalog::Halt;
use entailkit_evidence::{
    Charge, Criterion, Meter, Mismatch, Position, Rank, SCHEDULE, TerminationCertificate,
    Unsupported,
};
use entailkit_ir::{Operand, PreparedTheory, Rule, Sign, SignedAtom};
use entailkit_terms::{SymbolId, TermId};

/// A step from one position to another: the position it leads to and, for
/// a creating edge, the rule that creates the witness.
type Edge = (usize, Option<u32>);

/// Searches for a certificate that the chase of the rules of a theory ends,
/// under the one criterion that is implemented: weak acyclicity over
/// positions refined by constants.
///
/// The whole theory is read and no question, because a certificate about
/// some of the rules does not hold for all of them. The proposal is checked
/// by the kernel and not here. The ranks are the least ones, in the order
/// of the content of their positions. The reservations are attributed to
/// [`Charge::Reading`]: a step for each entry of a rule read, for each
/// position, for each edge, and for each operand of two positions compared.
///
/// # Errors
///
/// Returns [`Halt::Unsupported`] with [`Unsupported::Uncertified`] for
/// rules that are not weakly acyclic and with [`Unsupported::Operand`] for
/// an argument that is neither a constant nor a rule variable, and
/// [`Halt::Stopped`] when the meter refuses a reservation.
pub fn certify(
    theory: &PreparedTheory,
    meter: &mut dyn Meter,
) -> Result<TerminationCertificate, Halt> {
    meter.attribute(Charge::Reading);
    let mut graph = Graph::default();
    for (position, rule) in (0_u32..).zip(theory.rules()) {
        meter.reserve(1)?;
        graph.rule(theory, position, rule, meter)?;
    }
    graph.flows(meter)?;
    let ranks = graph.ranks(meter)?;
    let mut ordered = Vec::with_capacity(ranks.len());
    for (position, rank) in graph.index.into_keys().zip(ranks) {
        ordered.push((content(theory, &position)?, Rank { position, rank }));
    }
    ordered.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
    Ok(TerminationCertificate {
        criterion: Criterion::WeakAcyclicity,
        law: Criterion::WeakAcyclicity.law(),
        program: theory.program(),
        schedule: SCHEDULE.into(),
        sources: Box::default(),
        ranks: ordered.into_iter().map(|(_, rank)| rank).collect(),
    })
}

/// A slot of a signed relation.
type Slot = (Sign, SymbolId, u32);

/// What a position is, by content.
type Content = (Sign, Digest, u32, Vec<Option<Digest>>);

fn content(theory: &PreparedTheory, position: &Position) -> Result<Content, Halt> {
    let terms = theory.terms();
    let constants = position.constants.iter();
    let constants = constants.map(|held| held.map(|term| terms.digest(term)).transpose());
    Ok((
        position.sign,
        terms.symbol_digest(position.relation)?,
        position.slot,
        constants.collect::<Result<_, _>>()?,
    ))
}

/// The positions of the rules with the steps between them.
#[derive(Default)]
struct Graph {
    index: BTreeMap<Position, usize>,
    edges: Vec<Vec<Edge>>,
    /// The positions at which some head writes a value.
    written: BTreeSet<usize>,
    /// The positions at which some body reads a value its head uses.
    read: BTreeSet<usize>,
}

impl Graph {
    fn node(&mut self, position: Position) -> usize {
        let next = self.edges.len();
        let node = *self.index.entry(position).or_insert(next);
        if node == next {
            self.edges.push(Vec::new());
        }
        node
    }

    fn link(&mut self, from: usize, edge: Edge, meter: &mut dyn Meter) -> Result<(), Halt> {
        meter.reserve(1)?;
        if let Some(edges) = self.edges.get_mut(from) {
            edges.push(edge);
        }
        Ok(())
    }

    /// Adds the positions of one rule and the edges between them.
    fn rule(
        &mut self,
        theory: &PreparedTheory,
        position: u32,
        rule: &Rule,
        meter: &mut dyn Meter,
    ) -> Result<(), Halt> {
        let body = places(theory, rule, &rule.body, meter)?;
        let head = places(theory, rule, &rule.head, meter)?;
        let mut heads: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (variable, place) in head {
            let node = self.node(place);
            self.written.insert(node);
            heads.entry(variable).or_default().push(node);
        }
        let created = heads.split_off(&rule.universals());
        for (variable, place) in body {
            let Some(targets) = heads.get(&variable) else {
                continue;
            };
            let node = self.node(place);
            self.read.insert(node);
            for &target in targets {
                self.link(node, (target, None), meter)?;
            }
            for &target in created.values().flatten() {
                self.link(node, (target, Some(position)), meter)?;
            }
        }
        Ok(())
    }

    /// Adds an edge from each position written to each compatible position
    /// read.
    fn flows(&mut self, meter: &mut dyn Meter) -> Result<(), Halt> {
        let mut slots: BTreeMap<Slot, Vec<(&Position, usize)>> = BTreeMap::new();
        for (position, &node) in &self.index {
            let slot = (position.sign, position.relation, position.slot);
            slots.entry(slot).or_default().push((position, node));
        }
        let mut flows = Vec::new();
        for places in slots.values() {
            let written = places
                .iter()
                .filter(|(_, node)| self.written.contains(node));
            for &(position, from) in written {
                let read = places.iter().filter(|(_, node)| self.read.contains(node));
                for &(other, to) in read {
                    let width = position.constants.len() as u64;
                    meter.reserve(width.saturating_add(1))?;
                    if from != to && compatible(position, other) {
                        flows.push((from, to));
                    }
                }
            }
        }
        for (from, to) in flows {
            self.link(from, (to, None), meter)?;
        }
        Ok(())
    }

    /// The rank of each position in the order of the index, or the refusal
    /// of rules with a cycle through a creating edge. The refusal names the
    /// first rule whose witness such a cycle creates.
    fn ranks(&self, meter: &mut dyn Meter) -> Result<Vec<u32>, Halt> {
        let fault = Halt::Failed(Mismatch::Length);
        let (part, parts) = self.parts(meter)?;
        let home = |node: usize| part.get(node).copied().ok_or(fault);
        let mut refused: Option<u32> = None;
        let mut ranks = vec![0_u32; parts.len()];
        // A part comes after every part it leads to, so the reverse order
        // reads a part after every part that leads to it.
        for (from, members) in parts.iter().enumerate().rev() {
            let rank = ranks.get(from).copied().ok_or(fault)?;
            for &(target, creates) in members
                .iter()
                .filter_map(|&node| self.edges.get(node))
                .flatten()
            {
                meter.reserve(1)?;
                let to = home(target)?;
                if to == from {
                    let least = creates.into_iter().chain(refused).min();
                    refused = least;
                    continue;
                }
                let reached = rank.saturating_add(u32::from(creates.is_some()));
                let slot = ranks.get_mut(to).ok_or(fault)?;
                *slot = reached.max(*slot);
            }
        }
        if let Some(rule) = refused {
            return Err(Unsupported::Uncertified { rule }.into());
        }
        let nodes = self.index.values();
        nodes
            .map(|&node| ranks.get(home(node)?).copied().ok_or(fault))
            .collect()
    }

    /// The strongly connected parts of the graph, each after every part it
    /// leads to, and the part of each node.
    fn parts(&self, meter: &mut dyn Meter) -> Result<(Vec<usize>, Vec<Vec<usize>>), Halt> {
        const OPEN: usize = usize::MAX;
        let mut part = vec![OPEN; self.edges.len()];
        let mut parts: Vec<Vec<usize>> = Vec::new();
        // The number of each node in the order the walk enters it, and the
        // least number it reaches among the nodes that have no part yet.
        let mut numbers: Vec<Option<(usize, usize)>> = vec![None; self.edges.len()];
        let mut entered = 0;
        let mut stack = Vec::new();
        for root in 0..self.edges.len() {
            if numbers.get(root) != Some(&None) {
                continue;
            }
            let mut frames = vec![(root, 0_usize)];
            while let Some((node, taken)) = frames.pop() {
                meter.reserve(1)?;
                if taken == 0 {
                    set(&mut numbers, node, Some((entered, entered)));
                    entered += 1;
                    stack.push(node);
                } else if let Some(&(child, _)) = self.edge(node, taken - 1) {
                    lower(&mut numbers, &part, node, child);
                }
                if let Some(&(child, _)) = self.edge(node, taken) {
                    frames.push((node, taken + 1));
                    if numbers.get(child) == Some(&None) {
                        frames.push((child, 0));
                    }
                    continue;
                }
                let own = numbers.get(node).copied().flatten();
                if own.is_some_and(|(number, low)| number == low) {
                    let mut members = Vec::new();
                    while let Some(member) = stack.pop() {
                        set(&mut part, member, parts.len());
                        members.push(member);
                        if member == node {
                            break;
                        }
                    }
                    parts.push(members);
                }
            }
        }
        Ok((part, parts))
    }

    fn edge(&self, node: usize, place: usize) -> Option<&Edge> {
        self.edges.get(node)?.get(place)
    }
}

fn set<T>(entries: &mut [T], at: usize, value: T) {
    if let Some(slot) = entries.get_mut(at) {
        *slot = value;
    }
}

/// Lets a node reach what a child reaches, unless the child has a part.
fn lower(numbers: &mut [Option<(usize, usize)>], part: &[usize], node: usize, child: usize) {
    if part.get(child).is_some_and(|&part| part != usize::MAX) {
        return;
    }
    let reached = numbers.get(child).copied().flatten();
    if let Some((slot, (_, low))) = numbers.get_mut(node).and_then(Option::as_mut).zip(reached) {
        slot.1 = low.min(slot.1);
    }
}

/// Whether some row can be written at one position and read at the other.
fn compatible(left: &Position, right: &Position) -> bool {
    let agree = |(left, right): (&Option<TermId>, &Option<TermId>)| match (left, right) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    };
    left.constants.iter().zip(&right.constants).all(agree)
}

/// Each variable of some atoms of a rule with the position it stands at.
fn places(
    theory: &PreparedTheory,
    rule: &Rule,
    atoms: &[SignedAtom],
    meter: &mut dyn Meter,
) -> Result<Vec<(u32, Position)>, Halt> {
    let width = u32::try_from(rule.variables.len()).unwrap_or(u32::MAX);
    let mut places = Vec::new();
    for atom in atoms {
        let arguments = theory.arguments(atom.term)?;
        meter.reserve(1_u64.saturating_add(arguments.len() as u64))?;
        let mut constants = Vec::with_capacity(arguments.len());
        let mut variables = Vec::new();
        for (slot, &argument) in (0_u32..).zip(arguments) {
            match theory.operand(argument, width)? {
                Some(Operand::Constant(term)) => constants.push(Some(term)),
                Some(Operand::Variable(variable)) => {
                    constants.push(None);
                    variables.push((slot, variable));
                }
                None => {
                    let (atom, position) = (atom.occurrence, slot);
                    return Err(Unsupported::Operand { atom, position }.into());
                }
            }
        }
        for (slot, variable) in variables {
            meter.reserve(constants.len() as u64)?;
            let position = Position {
                sign: atom.sign,
                relation: atom.relation,
                slot,
                constants: constants.as_slice().into(),
            };
            places.push((variable, position));
        }
    }
    Ok(places)
}
