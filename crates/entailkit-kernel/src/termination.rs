// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check that a chase of the rules of a theory ends.
//!
//! The check reads the positions of every rule from the theory, looks up
//! the rank the certificate gives each, and compares ranks. It computes no
//! rank and looks for no cycle.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::Digest;
use entailkit_evidence::{Criterion, Meter, Position, SCHEDULE, TerminationCertificate, Uncertain};
use entailkit_ir::{Operand, PreparedTheory, Rule, Sign, SignedAtom};
use entailkit_terms::{SymbolId, TermId};

use crate::{Reader, Refusal, count};

/// A checked statement that the chase of the rules of one theory ends under
/// the schedule [`SCHEDULE`], whatever the claims.
///
/// Only a successful [`check_termination`] creates one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Terminating {
    program: Digest,
    criterion: Criterion,
}

impl Terminating {
    /// The identity of the rules and the never-derive declarations.
    #[must_use]
    pub const fn program(&self) -> Digest {
        self.program
    }

    /// The criterion the rules satisfy.
    #[must_use]
    pub const fn criterion(&self) -> Criterion {
        self.criterion
    }
}

/// Checks a termination certificate against the rules of a theory.
///
/// The obligations are those of weak acyclicity over positions refined by
/// constants. For each variable that a rule body and its head share, each
/// position of the head that holds the variable has at least the rank of
/// each position of the body that does. Each position of the head that
/// holds an existential variable has a greater rank than each position of
/// the body that holds a shared variable. A position written by some rule
/// has at most the rank of every compatible position read by some rule.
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
    certificate: &TerminationCertificate,
    meter: &mut dyn Meter,
) -> Result<Terminating, Refusal> {
    let mut reader = Reader::read(theory, &[], meter)?;
    check(&mut reader, certificate)
}

/// Checks a certificate through the reader of a wider check.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    certificate: &TerminationCertificate,
) -> Result<Terminating, Refusal> {
    let criterion = certificate.criterion;
    stated(reader.theory, certificate)?;
    let mut ranked = Ranked::read(reader, certificate)?;
    for (position, rule) in (0_u32..).zip(reader.theory.rules()) {
        reader.meter.reserve(1)?;
        ranked.rule(reader, position, rule)?;
    }
    ranked.flows(reader)?;
    Ok(Terminating {
        program: certificate.program,
        criterion,
    })
}

/// Checks what the certificate says it is about.
fn stated(theory: &PreparedTheory, certificate: &TerminationCertificate) -> Result<(), Uncertain> {
    let (expected, found) = (certificate.criterion.law(), certificate.law);
    if found != expected {
        return Err(Uncertain::Law { expected, found });
    }
    let (expected, found) = (theory.program(), certificate.program);
    if found != expected {
        return Err(Uncertain::Program { expected, found });
    }
    if &*certificate.schedule != SCHEDULE {
        return Err(Uncertain::Schedule);
    }
    if !certificate.sources.is_empty() {
        return Err(Uncertain::Source);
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
type Slot = (Sign, SymbolId, u32);

/// The positions of one variable at the atoms of a body or a head.
type Places = Vec<(u32, Position)>;

impl<'a> Ranked<'a> {
    fn read(
        reader: &mut Reader<'_>,
        certificate: &'a TerminationCertificate,
    ) -> Result<Self, Refusal> {
        let mut ranked = BTreeMap::new();
        for (number, entry) in certificate.ranks.iter().enumerate() {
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
        let used: BTreeSet<u32> = head.iter().map(|(variable, _)| *variable).collect();
        let mut ranks: BTreeMap<u32, u32> = BTreeMap::new();
        for (variable, position) in &body {
            if used.contains(variable) {
                let entry = self.entry(rule, position)?;
                entry.read = true;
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
fn compatible(left: &Position, right: &Position) -> bool {
    let differ = |(left, right): (&Option<TermId>, &Option<TermId>)| {
        left.is_some() && right.is_some() && left != right
    };
    !left.constants.iter().zip(&right.constants).any(differ)
}

/// Each variable of some atoms of a rule with the position it stands at.
fn places(reader: &mut Reader<'_>, atoms: &[SignedAtom], law: &Rule) -> Result<Places, Refusal> {
    let mut places = Places::new();
    for atom in atoms {
        let operands = reader.pattern(atom, count(law.variables.len()))?;
        let constant = |operand: &Operand| match *operand {
            Operand::Constant(term) => Some(term),
            Operand::Variable(_) => None,
        };
        for (slot, operand) in (0_u32..).zip(&operands) {
            if let Operand::Variable(variable) = *operand {
                reader.meter.reserve(operands.len() as u64)?;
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
