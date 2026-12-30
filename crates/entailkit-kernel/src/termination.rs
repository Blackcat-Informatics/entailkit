// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check that a chase of the rules of a theory ends.
//!
//! The check reads the positions of every rule from the theory. For weak
//! acyclicity it looks up the rank the certificate gives each, and compares
//! ranks. It computes no rank and looks for no cycle. The modules `joint`,
//! `superweak` and `summary` hold the checks of the other criteria.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{Digest, bytes_of, gather_bytes, lists_bytes, map_bytes};
use entailkit_evidence::{
    Argument, Criterion, Meter, Position, Rank, SCHEDULE, TerminationCertificate, Uncertain,
    source_identity, source_size,
};
use entailkit_ir::{Operand, PreparedTheory, Rule, ScopeId, Sign, SignedAtom};
use entailkit_terms::{SymbolId, TermId};

use crate::{Reader, Refusal, count, joint, summary, superweak};

/// A checked statement that the chase of the rules of one theory ends under
/// the schedule [`SCHEDULE`] from one source.
///
/// Only a successful [`check_termination`] creates one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terminating {
    program: Digest,
    source: Digest,
    criterion: Criterion,
}

impl Terminating {
    /// The identity of the rules and the never-derive declarations, and of the
    /// constructor of triple terms when the theory has one.
    #[must_use]
    pub const fn program(&self) -> Digest {
        self.program
    }

    /// The identity of the snapshot and the scopes the chase starts from,
    /// which is [`source_identity`].
    #[must_use]
    pub const fn source(&self) -> Digest {
        self.source
    }

    /// The criterion the rules satisfy.
    #[must_use]
    pub const fn criterion(&self) -> Criterion {
        self.criterion
    }
}

/// Checks a termination certificate against the rules of a theory, for a
/// chase from the asserted claims of the selected scopes.
///
/// A triple term that a head builds is read as an existential variable of its
/// rule, whose value the variables of its parts determine. Weak acyclicity
/// alone covers such a rule. A certificate of another criterion states
/// nothing of the construction and is refused.
///
/// The certificate names the program, the schedule and the source, and each
/// is the one the theory and the scopes give.
///
/// The obligations follow the criterion of the certificate, over positions
/// refined by constants, and are read from the rules.
///
/// - **Weak acyclicity:** For each variable that a rule body and its head
///   share, each position of the head that holds the variable has at least
///   the rank of each position of the body that does. Each position of the
///   head that holds an existential variable has a greater rank than each
///   position of the body that holds a shared variable. A position written
///   by some rule has at most the rank of every compatible position read by
///   some rule.
/// - **Joint acyclicity:** Each existential variable has one reach, which
///   holds the positions its rule writes it at. Take a reach, a rule and a
///   variable that the body and the head of the rule share, and let each
///   position of the body that holds the variable be compatible with a
///   position of the reach. Then the reach holds each position of the head
///   that holds the variable, and the reach of each existential variable of
///   the rule has a greater rank.
/// - **Restricted joint acyclicity:** The same, except where a block covers
///   the reach, the rule and the variable. The steps of each block are
///   replayed, and its rows satisfy the head of the rule.
/// - **Super-weak acyclicity:** The same as joint acyclicity, with the
///   operands of the head atoms in place of positions. A position of the
///   body is compatible with an operand of a head atom when it is the same
///   operand and the two atoms have a common instance, their variables apart.
///   Each existential variable stands for a term over the variables that its
///   rule shares between body and head.
/// - **Model-summarizing acyclicity:** Each existential variable has one
///   value with a rank. Take the rows that the certificate lists, with every
///   row over the constants of the rules, or over one value where the rules
///   have none. For each way a
///   body holds in these rows, the head holds with the values of the
///   existential variables, and each of them has a greater rank than every
///   such value that the head uses from the body.
///
/// Every reservation is attributed to
/// [`Charge::Checking`](entailkit_evidence::Charge::Checking).
///
/// # Errors
///
/// Returns [`Refusal::Mismatch`] with
/// [`Mismatch::Termination`](entailkit_evidence::Mismatch::Termination) for
/// the first obligation that fails and with
/// [`Mismatch::Unsupported`](entailkit_evidence::Mismatch::Unsupported) for
/// an atom whose argument is neither a constant nor a rule variable. Returns
/// [`Refusal::Stopped`] when the meter refuses a reservation.
pub fn check_termination(
    theory: &PreparedTheory,
    premises: &[ScopeId],
    certificate: &TerminationCertificate,
    meter: &mut dyn Meter,
) -> Result<Terminating, Refusal> {
    let mut reader = Reader::read(theory, premises, meter)?;
    check(&mut reader, certificate)
}

/// Checks a certificate through the reader of a wider check.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    certificate: &TerminationCertificate,
) -> Result<Terminating, Refusal> {
    let mark = reader.mark();
    stated(reader, certificate)?;
    if !matches!(certificate.argument, Argument::Ranks(_)) {
        uncovered(reader)?;
    }
    match &certificate.argument {
        Argument::Ranks(ranks) => ranked(reader, ranks)?,
        Argument::Joint(reaches) => joint::check(reader, reaches, &[])?,
        Argument::Restricted { reaches, blocks } => joint::check(reader, reaches, blocks)?,
        Argument::SuperWeak(traces) => superweak::check(reader, traces)?,
        Argument::Summary { witnesses, tables } => summary::check(reader, witnesses, tables)?,
    }
    reader.rewind(mark);
    Ok(Terminating {
        program: certificate.program,
        source: certificate.source,
        criterion: certificate.criterion(),
    })
}

/// Refuses a rule that builds a triple term. Every criterion but weak
/// acyclicity states what it does of the witnesses of one rule, and two rules
/// can build one triple term. The construction counts as the variable after
/// the existential ones, for which the certificate has no entry.
fn uncovered(reader: &mut Reader<'_>) -> Result<(), Refusal> {
    let theory = reader.theory;
    if !theory.constructs() {
        return Ok(());
    }
    reader.meter.reserve(theory.rules().len() as u64)?;
    for (rule, law) in (0_u32..).zip(theory.rules()) {
        if theory.constructions(law)? > 0 {
            let variable = law.existentials;
            return Err(Uncertain::Unreached { rule, variable }.into());
        }
    }
    Ok(())
}

/// Checks the ranks of a certificate of weak acyclicity.
fn ranked(reader: &mut Reader<'_>, ranks: &[Rank]) -> Result<(), Refusal> {
    let mut ranked = Ranked::read(reader, ranks)?;
    for (position, rule) in (0_u32..).zip(reader.theory.rules()) {
        reader.meter.reserve(1)?;
        let mark = reader.mark();
        ranked.rule(reader, position, rule)?;
        reader.rewind(mark);
    }
    ranked.flows(reader)
}

/// Checks what the certificate says it is about.
fn stated(reader: &mut Reader<'_>, certificate: &TerminationCertificate) -> Result<(), Refusal> {
    let (expected, found) = (certificate.criterion().law(), certificate.law);
    if found != expected {
        return Err(Uncertain::Law { expected, found }.into());
    }
    let (expected, found) = (reader.theory.program(), certificate.program);
    if found != expected {
        return Err(Uncertain::Program { expected, found }.into());
    }
    if &*certificate.schedule != SCHEDULE {
        return Err(Uncertain::Schedule.into());
    }
    let selected = reader.scopes.len();
    reader
        .meter
        .reserve(1_u64.saturating_add(selected as u64))?;
    reader.hold(source_size(selected))?;
    let scopes = reader.scopes.iter().copied();
    let (expected, found) = (source_identity(reader.theory, scopes)?, certificate.source);
    if found != expected {
        return Err(Uncertain::Source { expected, found }.into());
    }
    Ok(())
}

/// One entry of the ranks and how the rules use its position.
struct Entry {
    number: u32,
    rank: u32,
    written: bool,
    read: bool,
}

/// The entries of a certificate by position. The positions of one slot of
/// one signed relation are consecutive.
struct Ranked<'a>(BTreeMap<&'a Position, Entry>);

/// A slot of a signed relation.
pub(crate) type Slot = (Sign, SymbolId, u32);

/// The positions of one variable at the atoms of a body or a head.
pub(crate) type Places = Vec<(u32, Position)>;

impl<'a> Ranked<'a> {
    fn read(reader: &mut Reader<'_>, ranks: &'a [Rank]) -> Result<Self, Refusal> {
        reader.hold(map_bytes::<(&Position, Entry)>(ranks.len()))?;
        let mut ranked = BTreeMap::new();
        for (number, entry) in ranks.iter().enumerate() {
            let width = entry.position.constants.len() as u64;
            reader.meter.reserve(width.saturating_add(1))?;
            let number = count(number);
            let held = Entry {
                number,
                rank: entry.rank,
                written: false,
                read: false,
            };
            if ranked.insert(&entry.position, held).is_some() {
                return Err(Uncertain::Position { entry: number }.into());
            }
        }
        Ok(Self(ranked))
    }

    /// Checks the order of the ranks of one rule, and marks each position
    /// it reads or writes.
    fn rule(&mut self, reader: &mut Reader<'_>, rule: u32, law: &Rule) -> Result<(), Refusal> {
        let universals = law.universals();
        let body = places(reader, &law.body, law)?;
        let head = places(reader, &law.head, law)?;
        let read = map_bytes::<(u32, u32)>(body.len());
        reader.hold(gather_bytes::<u32>(head.len()).saturating_add(read))?;
        let used: BTreeSet<u32> = head.iter().map(|(variable, _)| *variable).collect();
        let used = parted(reader, law, used)?;
        let mut ranks: BTreeMap<u32, u32> = BTreeMap::new();
        for (variable, position) in &body {
            if used.contains(variable) {
                let entry = self.entry(rule, position)?;
                entry.read = true;
                // The obligation holds for each position that is read, so
                // the highest of them stands for all.
                let highest = ranks.entry(*variable).or_insert(entry.rank);
                *highest = entry.rank.max(*highest);
            }
        }
        let highest = ranks.values().max().copied();
        for (variable, position) in &head {
            let entry = self.entry(rule, position)?;
            entry.written = true;
            let ordered = if *variable < universals {
                ranks.get(variable).is_none_or(|&rank| rank <= entry.rank)
            } else {
                highest.is_none_or(|rank| rank < entry.rank)
            };
            if !ordered {
                return Err(Uncertain::Order { rule }.into());
            }
        }
        Ok(())
    }

    fn entry(&mut self, rule: u32, position: &Position) -> Result<&mut Entry, Uncertain> {
        let entry = self.0.get_mut(position);
        entry.ok_or(Uncertain::Unranked { rule })
    }

    /// Checks that no written position is above a compatible read one, and
    /// that every entry is of a position some rule has. A pair of positions
    /// of one slot takes a step and one for each operand.
    fn flows(&self, reader: &mut Reader<'_>) -> Result<(), Refusal> {
        let listed = lists_bytes::<(&Position, &Entry)>(self.0.len(), self.0.len());
        let slots = map_bytes::<(Slot, Vec<(&Position, &Entry)>)>(self.0.len());
        reader.hold(slots.saturating_add(listed))?;
        let mut slots: BTreeMap<Slot, Vec<(&Position, &Entry)>> = BTreeMap::new();
        for (&position, entry) in &self.0 {
            reader.meter.reserve(1)?;
            if !(entry.written || entry.read) {
                let entry = entry.number;
                return Err(Uncertain::Position { entry }.into());
            }
            let slot = (position.sign, position.relation, position.slot);
            slots.entry(slot).or_default().push((position, entry));
        }
        for places in slots.values() {
            for (position, written) in places.iter().filter(|(_, entry)| entry.written) {
                for (other, read) in places.iter().filter(|(_, entry)| entry.read) {
                    let width = position.constants.len() as u64;
                    reader.meter.reserve(width.saturating_add(1))?;
                    if written.rank > read.rank && compatible(position, other) {
                        let (written, read) = (written.number, read.number);
                        return Err(Uncertain::Flow { written, read }.into());
                    }
                }
            }
        }
        Ok(())
    }
}

/// Whether some row can be read at both positions of one slot.
pub(crate) fn compatible(left: &Position, right: &Position) -> bool {
    let differ = |(left, right): (&Option<TermId>, &Option<TermId>)| {
        left.is_some() && right.is_some() && left != right
    };
    !left.constants.iter().zip(&right.constants).any(differ)
}

/// Adds the variables that the triple terms of a head are made of to those
/// that the head uses.
fn parted(
    reader: &mut Reader<'_>,
    law: &Rule,
    mut used: BTreeSet<u32>,
) -> Result<BTreeSet<u32>, Refusal> {
    if reader.theory.constructions(law)? == 0 {
        return Ok(used);
    }
    let mut built = Vec::new();
    for atom in &law.head {
        reader.head(atom, count(law.variables.len()), &mut built)?;
    }
    reader.hold(gather_bytes::<u32>(built.len().saturating_mul(3)))?;
    used.extend(built.iter().flatten().filter_map(|part| match *part {
        Operand::Constant(_) => None,
        Operand::Variable(variable) => Some(variable),
    }));
    Ok(used)
}

/// Each variable of some atoms of a rule with the position it stands at. A
/// triple term that an atom builds stands as a variable after those of the
/// rule.
pub(crate) fn places(
    reader: &mut Reader<'_>,
    atoms: &[SignedAtom],
    law: &Rule,
) -> Result<Places, Refusal> {
    let mut places = Places::new();
    let mut built = Vec::new();
    for atom in atoms {
        // The operands stay held with the places until the caller is done.
        let operands = reader.head(atom, count(law.variables.len()), &mut built)?;
        let constant = |operand: &Operand| match *operand {
            Operand::Constant(term) => Some(term),
            Operand::Variable(_) => None,
        };
        for (slot, operand) in (0_u32..).zip(&operands) {
            if let Operand::Variable(variable) = *operand {
                reader.meter.reserve(operands.len() as u64)?;
                reader.hold(bytes_of::<Option<TermId>>(operands.len()))?;
                reader.grow(&mut places)?;
                let position = Position {
                    sign: atom.sign,
                    relation: atom.relation,
                    slot,
                    constants: operands.iter().map(constant).collect(),
                };
                places.push((variable, position));
            }
        }
    }
    Ok(places)
}
