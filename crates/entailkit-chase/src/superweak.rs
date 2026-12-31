// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The search for a certificate of super-weak acyclicity.
//!
//! The walk is that of joint acyclicity with the atoms of the rules as its
//! places. A value goes from a head atom to a body literal only when the two
//! have a common instance. The variables of the two rules are apart, and an
//! existential variable of the head stands for a term over the variables that
//! its rule shares between body and head.
//!
//! The walk keeps the head atoms that write a witness and not the way it came
//! to them. A rule that copies a row writes an atom of its own variables, so
//! what the first head atom said about equal operands is lost behind it.

use alloc::collections::BTreeSet;
use alloc::vec::Vec;
use core::cmp::Ordering;

use entailkit_core::{Scratch, bytes_of};
use entailkit_datalog::Halt;
use entailkit_evidence::{Argument, Criterion, HeadPlace, Refusals, Trace, Unsupported};
use entailkit_ir::{Operand, PreparedTheory, Rule, SignedAtom};
use entailkit_terms::TermId;

use crate::acyclicity::{Desk, Slot};
use crate::joint::{Analysis, Place};

/// An operand of an atom of a rule.
///
/// The order is that of the places. It is used among the heads alone or
/// among the bodies alone.
#[derive(Clone)]
struct Occurrence<'a> {
    theory: &'a PreparedTheory,
    rule: &'a Rule,
    atom: &'a SignedAtom,
    place: HeadPlace,
}

impl PartialEq for Occurrence<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.place == other.place
    }
}

impl Eq for Occurrence<'_> {}

impl PartialOrd for Occurrence<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Occurrence<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.place.cmp(&other.place)
    }
}

/// Argues that the rules are super-weakly acyclic, or returns `None` for
/// rules that are not and records the refusal.
pub(crate) fn argue(
    theory: &PreparedTheory,
    refusals: &mut Refusals,
    desk: &mut Desk<'_>,
) -> Result<Option<Argument>, Halt> {
    let start = desk.memory.held();
    let read = |position: u32, rule, atoms, desk: &mut Desk<'_>| {
        occurrences(theory, (position, rule), atoms, desk)
    };
    let analysis = Analysis::read(theory, read, desk)?;
    let found = match analysis.reaches(None, desk)? {
        Ok(found) => found,
        Err(rule) => {
            refusals.record(Criterion::SuperWeakAcyclicity, rule);
            drop(analysis);
            desk.memory.rewind(start, desk.meter);
            return Ok(None);
        }
    };
    // The list moves to a space of its own number.
    let listed = bytes_of::<Trace>(found.len()).saturating_mul(2);
    desk.memory.hold(listed, desk.meter)?;
    let mut traces = Vec::with_capacity(found.len());
    for found in found {
        let number = found.places.values().map(BTreeSet::len).sum();
        let listed = bytes_of::<HeadPlace>(number).saturating_mul(2);
        desk.memory.hold(listed, desk.meter)?;
        let mut places = Vec::with_capacity(number);
        places.extend(found.places.values().flatten().map(|held| held.place));
        places.sort_unstable();
        traces.push(Trace {
            rule: found.rule,
            variable: found.variable,
            places: places.into(),
            rank: found.rank,
        });
    }
    Ok(Some(Argument::SuperWeak(traces.into())))
}

/// Each variable of some atoms of a rule with the operand it stands at.
fn occurrences<'a>(
    theory: &'a PreparedTheory,
    (position, rule): (u32, &'a Rule),
    atoms: &'a [SignedAtom],
    desk: &mut Desk<'_>,
) -> Result<Vec<(u32, Occurrence<'a>)>, Halt> {
    let mut held = Vec::new();
    for (number, atom) in (0_u32..).zip(atoms) {
        let mut scratch = Scratch::default();
        let operands = operands(theory, rule, atom, &mut scratch, desk)?;
        for (slot, operand) in (0_u32..).zip(operands) {
            if let Operand::Variable(variable) = operand {
                desk.memory.grow(&mut held, 1, desk.meter)?;
                let place = HeadPlace {
                    rule: position,
                    atom: number,
                    slot,
                };
                let occurrence = Occurrence {
                    theory,
                    rule,
                    atom,
                    place,
                };
                held.push((variable, occurrence));
            }
        }
        scratch.end(desk.meter);
    }
    Ok(held)
}

/// The operands of an atom, held in a scratch space.
fn operands(
    theory: &PreparedTheory,
    rule: &Rule,
    atom: &SignedAtom,
    scratch: &mut Scratch,
    desk: &mut Desk<'_>,
) -> Result<Vec<Operand>, Halt> {
    let width = u32::try_from(rule.variables.len()).unwrap_or(u32::MAX);
    let arguments = theory.arguments(atom.term)?;
    let number = arguments.len();
    desk.meter.reserve((number as u64).saturating_add(1))?;
    scratch.hold(bytes_of::<Operand>(number), desk.meter)?;
    let mut operands = Vec::with_capacity(number);
    for (position, &argument) in (0_u32..).zip(arguments) {
        let atom = atom.occurrence;
        let operand = theory.operand(argument, width)?;
        operands.push(operand.ok_or(Unsupported::Operand { atom, position })?);
    }
    Ok(operands)
}

/// What the operands of one class hold. Operands are of one class when every
/// common instance of the two atoms has one value at all of them.
#[derive(Clone, Copy, Default)]
struct Class {
    /// The class that this one is a part of, by a smaller number.
    joined: Option<usize>,
    constant: Option<TermId>,
    witness: Option<u32>,
    /// Whether a variable is there that every witness of the head is a term
    /// over.
    frontier: bool,
}

impl Place for Occurrence<'_> {
    fn slot(&self) -> Slot {
        (self.atom.sign, self.atom.relation, self.place.slot)
    }

    fn boxed(&self) -> u64 {
        0
    }

    /// Unifies the head atom with the body literal, whose variables are
    /// apart.
    fn feeds(&self, read: &Self, desk: &mut Desk<'_>) -> Result<bool, Halt> {
        let mut scratch = Scratch::default();
        let head = operands(self.theory, self.rule, self.atom, &mut scratch, desk)?;
        let body = operands(read.theory, read.rule, read.atom, &mut scratch, desk)?;
        let width = head.len() as u64;
        desk.meter.reserve(width.saturating_mul(width))?;
        let listed = bytes_of::<(Operand, Operand)>(head.len());
        let listed = listed.saturating_add(bytes_of::<Class>(head.len()));
        scratch.hold(listed, desk.meter)?;
        let pairs: Vec<_> = head.into_iter().zip(body).collect();
        let unified = unified(&pairs, self.rule.universals());
        drop(pairs);
        scratch.end(desk.meter);
        Ok(unified)
    }
}

/// Whether the operands of a head atom and those of a body literal have a
/// common instance.
///
/// Every operand is a constant or a variable but for the witnesses, which are
/// terms over all variables that the rule of the head shares. Two terms with
/// a witness in them are therefore equal only as one witness, and a class
/// with a witness and a variable of its frontier would hold a term that is a
/// part of itself.
fn unified(pairs: &[(Operand, Operand)], universals: u32) -> bool {
    let mut classes: Vec<Class> = Vec::with_capacity(pairs.len());
    for (place, (head, body)) in pairs.iter().enumerate() {
        let mut own = Class::default();
        match *head {
            Operand::Constant(term) => own.constant = Some(term),
            Operand::Variable(variable) if variable < universals => own.frontier = true,
            Operand::Variable(variable) => own.witness = Some(variable),
        }
        if let Operand::Constant(term) = *body {
            if own.constant.is_some_and(|held| held != term) {
                return false;
            }
            own.constant = Some(term);
        }
        classes.push(own);
        for (earlier, other) in pairs.iter().enumerate().take(place) {
            if other.0 == *head || other.1 == *body {
                let (left, right) = (root(&classes, earlier), root(&classes, place));
                if !join(&mut classes, left.min(right), left.max(right)) {
                    return false;
                }
            }
        }
    }
    classes.iter().all(Class::sound)
}

/// The class that holds all of another.
fn root(classes: &[Class], mut class: usize) -> usize {
    while let Some(joined) = classes.get(class).and_then(|held| held.joined) {
        class = joined;
    }
    class
}

/// Joins a class to an earlier one, and says whether one value can stand at
/// the operands of both.
fn join(classes: &mut [Class], into: usize, from: usize) -> bool {
    if into == from {
        return true;
    }
    let Some(part) = classes.get_mut(from) else {
        return false;
    };
    let held = *part;
    part.joined = Some(into);
    let Some(whole) = classes.get_mut(into) else {
        return false;
    };
    let differ = held
        .constant
        .zip(whole.constant)
        .is_some_and(|(a, b)| a != b)
        || held.witness.zip(whole.witness).is_some_and(|(a, b)| a != b);
    whole.constant = whole.constant.or(held.constant);
    whole.witness = whole.witness.or(held.witness);
    whole.frontier |= held.frontier;
    !differ && whole.sound()
}

impl Class {
    /// Whether a witness is there with nothing else that has a value.
    const fn sound(&self) -> bool {
        self.witness.is_none() || (self.constant.is_none() && !self.frontier)
    }
}
