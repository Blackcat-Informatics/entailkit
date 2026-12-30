// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check of super-weak acyclicity.
//!
//! The certificate names the operands of the head atoms that write the
//! witnesses of each existential variable. The obligations are those of joint
//! acyclicity. A value goes from a head atom to a body literal when some row
//! is an instance of both, which the check decides from the two atoms.

use alloc::collections::BTreeSet;
use alloc::vec;
use alloc::vec::Vec;
use core::cmp::Ordering;

use entailkit_core::bytes_of;
use entailkit_evidence::{HeadPlace, Trace, Uncertain};
use entailkit_ir::{Operand, Rule, SignedAtom};

use crate::joint::{Place, Stated, closed};
use crate::termination::Slot;
use crate::{Reader, Refusal, count};

/// An operand of an atom of a rule. The order is that of the places, among
/// the heads alone or among the bodies alone.
#[derive(Clone, Copy)]
struct Occurrence<'t> {
    rule: &'t Rule,
    atom: &'t SignedAtom,
    place: HeadPlace,
}

impl PartialEq for Occurrence<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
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

/// Checks the traces of a certificate.
pub(crate) fn check(reader: &mut Reader<'_>, traces: &[Trace]) -> Result<(), Refusal> {
    let theory = reader.theory;
    reader.hold(bytes_of::<Vec<Occurrence<'_>>>(traces.len()))?;
    let mut named = Vec::with_capacity(traces.len());
    for (entry, trace) in traces.iter().enumerate() {
        reader.hold(bytes_of::<Occurrence<'_>>(trace.places.len()))?;
        let mut places = Vec::with_capacity(trace.places.len());
        for &place in &trace.places {
            reader.meter.reserve(1)?;
            let rule = usize::try_from(place.rule).ok();
            let rule = rule.and_then(|rule| theory.rules().get(rule));
            let atom = usize::try_from(place.atom).ok();
            let atom = rule.zip(atom).and_then(|(rule, atom)| rule.head.get(atom));
            // Whether a variable stands at the operand is seen with the
            // places that the rules write.
            let Some((rule, atom)) = rule.zip(atom) else {
                let entry = count(entry);
                return Err(Uncertain::Reach { entry }.into());
            };
            places.push(Occurrence { rule, atom, place });
        }
        named.push(places);
    }
    reader.hold(bytes_of::<Stated<'_, Occurrence<'_>>>(traces.len()))?;
    let stated = traces.iter().zip(&named).map(|(trace, places)| Stated {
        rule: trace.rule,
        variable: trace.variable,
        rank: trace.rank,
        places,
    });
    let stated: Vec<_> = stated.collect();
    closed(reader, &stated, &BTreeSet::new(), occurrences)
}

/// Each variable of some atoms of a rule with the operand it stands at.
fn occurrences<'t>(
    reader: &mut Reader<'t>,
    position: u32,
    rule: &'t Rule,
    atoms: &'t [SignedAtom],
) -> Result<Vec<(u32, Occurrence<'t>)>, Refusal> {
    let mut held = Vec::new();
    for (number, atom) in atoms.iter().enumerate() {
        // The operands stay held until the caller is done.
        let operands = reader.pattern(atom, count(rule.variables.len()))?;
        for (slot, operand) in operands.iter().enumerate() {
            let Operand::Variable(variable) = *operand else {
                continue;
            };
            reader.grow(&mut held)?;
            let place = HeadPlace {
                rule: position,
                atom: count(number),
                slot: count(slot),
            };
            held.push((variable, Occurrence { rule, atom, place }));
        }
    }
    Ok(held)
}

impl Place for Occurrence<'_> {
    fn slot(&self) -> Slot {
        (self.atom.sign, self.atom.relation, self.place.slot)
    }

    fn width(&self) -> u64 {
        0
    }

    fn feeds(&self, reader: &mut Reader<'_>, read: &Self) -> Result<bool, Refusal> {
        let mark = reader.mark();
        let head = reader.pattern(self.atom, count(self.rule.variables.len()))?;
        let body = reader.pattern(read.atom, count(read.rule.variables.len()))?;
        let met = meet(reader, &head, &body, self.rule.universals())?;
        drop((head, body));
        reader.rewind(mark);
        Ok(met)
    }
}

/// Whether some row is an instance of a head atom and of a body literal.
///
/// Two operands hold one value in each such row when the head has one term at
/// both, when the body has, and when a third operand holds the value of
/// each. The check walks from every operand to all that hold its value and
/// compares what they are.
fn meet(
    reader: &mut Reader<'_>,
    head: &[Operand],
    body: &[Operand],
    universals: u32,
) -> Result<bool, Refusal> {
    let width = head.len();
    let walk = bytes_of::<usize>(width).saturating_add(bytes_of::<bool>(width));
    reader.hold(walk)?;
    let atoms = || head.iter().zip(body);
    let mut open = Vec::with_capacity(width);
    for (start, first) in atoms().enumerate() {
        let mut seen = vec![false; width];
        open.push((start, first));
        if let Some(seen) = seen.get_mut(start) {
            *seen = true;
        }
        while let Some((_, reached)) = open.pop() {
            reader.meter.reserve((width as u64).saturating_add(1))?;
            if apart(first, reached, universals) {
                return Ok(false);
            }
            for ((place, next), seen) in atoms().enumerate().zip(&mut seen) {
                if !*seen && (next.0 == reached.0 || next.1 == reached.1) {
                    *seen = true;
                    open.push((place, next));
                }
            }
        }
    }
    Ok(true)
}

/// Whether what stands at two operands of a row, each a term of the head and
/// one of the body, can never be one value.
///
/// A witness is a term over all variables its rule shares between body and
/// head. It is no constant, no witness of another variable and none of the
/// values of these variables.
fn apart(left: (&Operand, &Operand), right: (&Operand, &Operand), universals: u32) -> bool {
    let witness = |operand: &Operand| match *operand {
        Operand::Variable(variable) if variable >= universals => Some(variable),
        _ => None,
    };
    let constant = |(head, body): (&Operand, &Operand)| {
        [*head, *body]
            .into_iter()
            .filter_map(|operand| match operand {
                Operand::Constant(term) => Some(term),
                Operand::Variable(_) => None,
            })
    };
    if let Some(made) = witness(left.0) {
        return witness(right.0) != Some(made)
            || constant(left).chain(constant(right)).next().is_some();
    }
    constant(left).any(|held| constant(right).any(|other| other != held))
}
