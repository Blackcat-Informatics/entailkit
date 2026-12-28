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
//! greatest number of creating edges on a path to it.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::Digest;
use entailkit_datalog::Halt;
use entailkit_evidence::{
    Argument, Aside, Charge, Meter, Position, Rank, SCHEDULE, TerminationCertificate, Unsupported,
    source_identity,
};
use entailkit_ir::{Operand, PreparedTheory, Rule, ScopeId, Sign, SignedAtom};
use entailkit_terms::{SymbolId, TermId};

use crate::cycles::Steps;
use crate::joint;

/// Searches for a certificate that the chase of the rules of a theory ends,
/// and binds it to the asserted claims of the selected scopes.
///
/// The search reads no claim. Under another selection or over other claims
/// it finds the same argument, and the certificate names another source.
///
/// The criteria are tried in one order, and the certificate is stated under
/// the first that the rules satisfy: weak acyclicity, joint acyclicity and
/// restricted joint acyclicity, all over positions refined by constants.
/// Each covers every theory that one before it covers.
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
/// the rules with no existential variable over the rows of two rules.
///
/// A stopped search leaves nothing behind. A later call starts it again and
/// ends with the same certificate or the same refusal.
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
    meter: &mut dyn Meter,
) -> Result<TerminationCertificate, Halt> {
    meter.attribute(Charge::Reading);
    meter.reserve(1_u64.saturating_add(premises.len() as u64))?;
    let source = source_identity(theory, premises.iter().copied()).map_err(Halt::Failed)?;
    // The search keeps nothing, so no part of it is a step of the caller.
    let meter = &mut Aside::new(meter);
    let argument = match weak(theory, meter)? {
        Some(argument) => argument,
        None => joint::argue(theory, meter)?,
    };
    let certificate = TerminationCertificate {
        law: 0,
        program: theory.program(),
        schedule: SCHEDULE.into(),
        source,
        argument,
    };
    let law = certificate.criterion().law();
    Ok(TerminationCertificate { law, ..certificate })
}

/// The ranks of the positions of the rules, or `None` for rules that are
/// not weakly acyclic.
fn weak(theory: &PreparedTheory, meter: &mut dyn Meter) -> Result<Option<Argument>, Halt> {
    let mut graph = Graph::default();
    for (position, rule) in (0_u32..).zip(theory.rules()) {
        meter.reserve(1)?;
        graph.rule(theory, position, rule, meter)?;
    }
    graph.flows(meter)?;
    let Ok(ranks) = graph.steps.ranks(meter)? else {
        return Ok(None);
    };
    let mut ordered = Vec::with_capacity(ranks.len());
    for (position, node) in graph.index {
        if let Some(&rank) = ranks.get(node) {
            ordered.push((content(theory, &position)?, Rank { position, rank }));
        }
    }
    ordered.sort_unstable_by(|(left, _), (right, _)| left.cmp(right));
    let ranks = ordered.into_iter().map(|(_, rank)| rank);
    Ok(Some(Argument::Ranks(ranks.collect())))
}

/// A slot of a signed relation.
pub(crate) type Slot = (Sign, SymbolId, u32);

/// What a position is, by content.
pub(crate) type Content = (Sign, Digest, u32, Vec<Option<Digest>>);

pub(crate) fn content(theory: &PreparedTheory, position: &Position) -> Result<Content, Halt> {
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
    steps: Steps,
    /// The positions at which some head writes a value.
    written: BTreeSet<usize>,
    /// The positions at which some body reads a value its head uses.
    read: BTreeSet<usize>,
}

impl Graph {
    fn node(&mut self, position: Position) -> usize {
        let steps = &mut self.steps;
        let node = self.index.entry(position);
        *node.or_insert_with(|| steps.node())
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
                self.steps.link(node, (target, None), meter)?;
            }
            for &target in created.values().flatten() {
                self.steps.link(node, (target, Some(position)), meter)?;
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
            self.steps.link(from, (to, None), meter)?;
        }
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

/// Each variable of some atoms of a rule with the position it stands at.
pub(crate) fn places(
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
