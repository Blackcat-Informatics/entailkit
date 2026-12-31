// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The search for a termination certificate, and the ranks of weak
//! acyclicity.
//!
//! The positions of the rules are the nodes of a graph. An edge leads from
//! each position a body reads a variable at to each position its head
//! holds the variable at, and from each position a head writes to each
//! compatible position a body reads. A creating edge leads from each
//! position of a variable that body and head share to each position of an
//! existential variable of the head. The rules are weakly acyclic when no
//! cycle has a creating edge, and the rank of a position is then the
//! greatest number of creating edges on a path to it. A triple term that a
//! head builds is read as an existential variable of the head.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{Digest, Scratch, bytes_of, listed, lists_bytes, map_bytes};
use entailkit_datalog::Halt;
use entailkit_evidence::{
    Argument, Aside, Charge, Criterion, Meter, Position, Rank, Refusals, SCHEDULE,
    TerminationCertificate, Unsupported, source_identity, source_size,
};
use entailkit_ir::{Operand, PreparedTheory, Rule, ScopeId, Sign, SignedAtom};
use entailkit_terms::{SymbolId, TermId};

use crate::cycles::Steps;
use crate::{joint, summary, superweak};

/// Searches for a certificate that the chase of the rules of a theory ends,
/// and binds it to the asserted claims of the selected scopes.
///
/// The search reads no claim. Under another selection or over other claims
/// it finds the same argument, and the certificate names another source.
///
/// The criteria are tried in one order, and the certificate is stated under
/// the first that the rules satisfy: weak acyclicity, joint acyclicity,
/// restricted joint acyclicity, super-weak acyclicity and model-summarizing
/// acyclicity. The first three
/// are over positions refined by constants, and each covers every theory
/// that one before it covers. The fourth is over the atoms of the rules and
/// covers every jointly acyclic theory. The fifth evaluates the rules and
/// covers every theory that the fourth covers. The restricted criterion
/// covers theories that neither of these does. Weak acyclicity alone covers a
/// theory with a rule that builds a triple term.
///
/// The whole theory is read and no question, because a certificate about
/// some of the rules does not hold for all of them. The proposal is checked
/// by the kernel and not here. The ranks, the positions and the reaches are
/// the least ones. Ranks and positions are in the order of their content,
/// and reaches in the order of the rules and their existential variables.
/// Blocks are in that order of the variable whose witness they are about,
/// and those of one variable in the order in which its reach was followed.
/// The reservations are
/// attributed to [`Charge::Reading`]: a step for each entry of a rule read,
/// for each position, for each edge, and for each operand of two positions
/// compared. The search for a block takes the steps of the evaluation of
/// the rules with no existential variable over the rows of two rules. A
/// summary takes the steps of an evaluation over every row of the constants
/// of the rules, whose number is reserved before the first is made.
///
/// A stopped search leaves nothing behind. A later call starts it again and
/// ends with the same certificate or the same refusal.
///
/// The certificate is held as memory at [`TerminationCertificate::memory`].
///
/// The call replaces `refusals` with each criterion that did not cover the
/// rules and the rule it failed at. They are there after a certificate, a
/// refusal and a stop. The criterion in progress at a stop is not one.
///
/// # Errors
///
/// Returns [`Halt::Unsupported`] with [`Unsupported::Uncertified`] for
/// rules that no criterion covers and with [`Unsupported::Operand`] for
/// an argument that is neither a constant nor a rule variable, and
/// [`Halt::Stopped`] when the meter refuses a reservation.
pub fn certify(
    theory: &PreparedTheory,
    premises: &[ScopeId],
    refusals: &mut Refusals,
    meter: &mut dyn Meter,
) -> Result<TerminationCertificate, Halt> {
    *refusals = Refusals::default();
    meter.attribute(Charge::Reading);
    meter.reserve(1_u64.saturating_add(premises.len() as u64))?;
    let mut memory = Scratch::default();
    memory.hold(source_size(premises.len()), meter)?;
    let source = source_identity(theory, premises.iter().copied()).map_err(Halt::Failed)?;
    memory.rewind(0, meter);
    memory.hold(SCHEDULE.len() as u64, meter)?;
    // The search keeps nothing, so no part of it is a step of the caller.
    let mut aside = Aside::new(meter);
    let desk = &mut Desk {
        meter: &mut aside,
        memory,
    };
    let argument = match weak(theory, desk)? {
        Ok(argument) => argument,
        // The other criteria follow the witnesses of one rule. Two rules can
        // build one triple term, so they do not cover a construction.
        Err(rule) => {
            refusals.record(Criterion::WeakAcyclicity, rule);
            if theory.constructing_rule().is_some() {
                return Err(Unsupported::Uncertified { rule }.into());
            }
            if let Some(argument) = joint::argue(theory, refusals, desk)? {
                argument
            } else if let Some(argument) = superweak::argue(theory, refusals, desk)? {
                argument
            } else {
                summary::argue(theory, refusals, desk)?
            }
        }
    };
    let certificate = TerminationCertificate {
        law: 0,
        program: theory.program(),
        schedule: SCHEDULE.into(),
        source,
        argument,
    };
    let law = certificate.criterion().law();
    desk.memory.keep(0, certificate.memory(), desk.meter);
    Ok(TerminationCertificate { law, ..certificate })
}

/// The meter of a certification and the memory it requests. What it builds
/// is held until a part of it is dropped as a whole, or until it ends.
pub(crate) struct Desk<'m> {
    pub(crate) meter: &'m mut dyn Meter,
    pub(crate) memory: Scratch,
}

impl Desk<'_> {
    /// Releases a discarded buffer while retaining later graph entries.
    fn discard(&mut self, bytes: u64) {
        let left = self.memory.held() - bytes;
        self.memory.rewind(left, self.meter);
    }

    fn discard_position(&mut self, place: Position) {
        let bytes = bytes_of::<Option<TermId>>(place.constants.len());
        drop(place);
        self.discard(bytes);
    }
}

/// Adds a node to a set of them.
fn include(nodes: &mut BTreeSet<usize>, node: usize, desk: &mut Desk<'_>) -> Result<(), Halt> {
    if !nodes.contains(&node) {
        desk.memory.enter::<usize, _>(nodes.len(), desk.meter)?;
        nodes.insert(node);
    }
    Ok(())
}

/// The ranks of the positions of the rules. For rules that are not weakly
/// acyclic, the first that creates a value on a cycle.
fn weak(theory: &PreparedTheory, desk: &mut Desk<'_>) -> Result<Result<Argument, u32>, Halt> {
    let mark = desk.memory.held();
    let mut graph = Graph::default();
    for (position, rule) in (0_u32..).zip(theory.rules()) {
        desk.meter.reserve(1)?;
        graph.rule(theory, position, rule, desk)?;
    }
    graph.flows(desk)?;
    let ranks = match graph.steps.ranks(desk)? {
        Ok(ranks) => ranks,
        Err(rule) => {
            drop(graph);
            desk.memory.rewind(mark, desk.meter);
            return Ok(Err(rule));
        }
    };
    let listed = bytes_of::<(Content, Rank, Rank)>(ranks.len());
    desk.memory.hold(listed, desk.meter)?;
    let mut ordered = Vec::with_capacity(ranks.len());
    for (position, node) in graph.index {
        if let Some(&rank) = ranks.get(node) {
            ordered.push((content(theory, &position, desk)?, Rank { position, rank }));
        }
    }
    ordered.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
    let ranks = ordered.into_iter().map(|(_, rank)| rank);
    Ok(Ok(Argument::Ranks(ranks.collect())))
}

/// A slot of a signed relation.
pub(crate) type Slot = (Sign, SymbolId, u32);

/// What a position is, by content.
pub(crate) type Content = (Sign, Digest, u32, Vec<Option<Digest>>);

pub(crate) fn content(
    theory: &PreparedTheory,
    position: &Position,
    desk: &mut Desk<'_>,
) -> Result<Content, Halt> {
    let terms = theory.terms();
    let width = position.constants.len();
    desk.memory
        .hold(bytes_of::<Option<Digest>>(width), desk.meter)?;
    let constants = position.constants.iter();
    let constants = constants.map(|held| held.map(|term| terms.digest(term)).transpose());
    Ok((
        position.sign,
        terms.symbol_digest(position.relation)?,
        position.slot,
        listed(constants)?,
    ))
}

/// The positions of the rules with the steps between them.
#[derive(Default)]
struct Graph {
    index: BTreeMap<Position, usize>,
    steps: Steps,
    /// The positions at which some head writes a value.
    written: BTreeSet<usize>,
    /// The positions at which some body reads a value its head uses.
    read: BTreeSet<usize>,
}

impl Graph {
    fn node(&mut self, position: Position, desk: &mut Desk<'_>) -> Result<usize, Halt> {
        if let Some(&node) = self.index.get(&position) {
            desk.discard_position(position);
            return Ok(node);
        }
        let entries = self.index.len();
        desk.memory
            .enter::<(Position, usize), _>(entries, desk.meter)?;
        let node = self.steps.node(desk)?;
        self.index.insert(position, node);
        Ok(node)
    }

    /// Adds the positions of one rule and the edges between them.
    fn rule(
        &mut self,
        theory: &PreparedTheory,
        position: u32,
        rule: &Rule,
        desk: &mut Desk<'_>,
    ) -> Result<(), Halt> {
        let body = places(theory, rule, &rule.body, desk)?;
        let head = places(theory, rule, &rule.head, desk)?;
        let body_bytes = bytes_of::<(u32, Position)>(body.capacity());
        let head_bytes = bytes_of::<(u32, Position)>(head.capacity());
        // The targets are parted into two maps.
        let targets = map_bytes::<(u32, Vec<usize>)>(head.len()).saturating_mul(2);
        let listed = lists_bytes::<usize>(head.len(), head.len());
        let mut scratch = Scratch::default();
        scratch.hold(targets.saturating_add(listed), desk.meter)?;
        let mut heads: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for (variable, place) in head {
            let node = self.node(place, desk)?;
            include(&mut self.written, node, desk)?;
            heads.entry(variable).or_default().push(node);
        }
        desk.discard(head_bytes);
        let created = heads.split_off(&rule.universals());
        for variable in parts(theory, rule, &mut scratch, desk)? {
            heads.entry(variable).or_default();
        }
        for (variable, place) in body {
            let Some(targets) = heads.get(&variable) else {
                desk.discard_position(place);
                continue;
            };
            let node = self.node(place, desk)?;
            include(&mut self.read, node, desk)?;
            for &target in targets {
                self.steps.link(node, (target, None), desk)?;
            }
            for &target in created.values().flatten() {
                self.steps.link(node, (target, Some(position)), desk)?;
            }
        }
        drop((heads, created));
        scratch.end(desk.meter);
        desk.discard(body_bytes);
        Ok(())
    }

    /// Adds an edge from each position written to each compatible position
    /// read.
    fn flows(&mut self, desk: &mut Desk<'_>) -> Result<(), Halt> {
        let number = self.index.len();
        let listed = lists_bytes::<(&Position, usize)>(number, number);
        let parted = map_bytes::<(Slot, Vec<(&Position, usize)>)>(number);
        let mut scratch = Scratch::default();
        scratch.hold(parted.saturating_add(listed), desk.meter)?;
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
                    desk.meter.reserve(width.saturating_add(1))?;
                    if from != to && compatible(position, other) {
                        scratch.grow(&mut flows, 1, desk.meter)?;
                        flows.push((from, to));
                    }
                }
            }
        }
        for (from, to) in flows {
            self.steps.link(from, (to, None), desk)?;
        }
        drop(slots);
        scratch.end(desk.meter);
        Ok(())
    }
}

/// Whether some row can be written at one position and read at the other.
pub(crate) fn compatible(left: &Position, right: &Position) -> bool {
    let agree = |(left, right): (&Option<TermId>, &Option<TermId>)| match (left, right) {
        (Some(left), Some(right)) => left == right,
        _ => true,
    };
    left.constants.iter().zip(&right.constants).all(agree)
}

/// The universal variables that the triple terms of a head are made of, each
/// with room for an entry of its own among the targets.
fn parts(
    theory: &PreparedTheory,
    rule: &Rule,
    scratch: &mut Scratch,
    desk: &mut Desk<'_>,
) -> Result<BTreeSet<u32>, Halt> {
    let mut parts = BTreeSet::new();
    let constructions = theory.constructions(rule)?;
    if constructions == 0 {
        return Ok(parts);
    }
    let width = u32::try_from(rule.variables.len()).unwrap_or(u32::MAX);
    let most = usize::try_from(constructions).unwrap_or(usize::MAX);
    let most = most.saturating_mul(3);
    let entries = map_bytes::<u32>(most).saturating_add(map_bytes::<(u32, Vec<usize>)>(most));
    scratch.hold(entries, desk.meter)?;
    for atom in &rule.head {
        let arguments = theory.arguments(atom.term)?;
        desk.meter.reserve(arguments.len() as u64)?;
        for &argument in arguments {
            let built = theory.construction(argument, width)?;
            parts.extend(built.iter().flatten().filter_map(|part| match *part {
                Operand::Variable(variable) if variable < rule.universals() => Some(variable),
                Operand::Variable(_) | Operand::Constant(_) => None,
            }));
        }
    }
    Ok(parts)
}

/// Each variable of some atoms of a rule with the position it stands at. A
/// triple term that an atom builds stands as a variable after those of the
/// rule.
pub(crate) fn places(
    theory: &PreparedTheory,
    rule: &Rule,
    atoms: &[SignedAtom],
    desk: &mut Desk<'_>,
) -> Result<Vec<(u32, Position)>, Halt> {
    let width = u32::try_from(rule.variables.len()).unwrap_or(u32::MAX);
    let mut places = Vec::new();
    let mut built = width;
    for atom in atoms {
        let arguments = theory.arguments(atom.term)?;
        desk.meter
            .reserve(1_u64.saturating_add(arguments.len() as u64))?;
        let listed = bytes_of::<(Option<TermId>, (u32, u32))>(arguments.len());
        let mut scratch = Scratch::default();
        scratch.hold(listed, desk.meter)?;
        let mut constants = Vec::with_capacity(arguments.len());
        let mut variables = Vec::with_capacity(arguments.len());
        for (slot, &argument) in (0_u32..).zip(arguments) {
            if theory.construction(argument, width)?.is_some() {
                constants.push(None);
                variables.push((slot, built));
                built = built.saturating_add(1);
                continue;
            }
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
            desk.meter.reserve(constants.len() as u64)?;
            let boxed = bytes_of::<Option<TermId>>(constants.len());
            desk.memory.hold(boxed, desk.meter)?;
            desk.memory.grow(&mut places, 1, desk.meter)?;
            let position = Position {
                sign: atom.sign,
                relation: atom.relation,
                slot,
                constants: constants.as_slice().into(),
            };
            places.push((variable, position));
        }
        drop(constants);
        scratch.end(desk.meter);
    }
    Ok(places)
}
