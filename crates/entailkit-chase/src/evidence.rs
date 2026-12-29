// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The proposal of a completed chase.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{Digest, Quantity, Scratch, bytes_of, listed};
use entailkit_datalog::{Ground, Halt, Instance};
use entailkit_evidence::{
    Chase, ChaseStep, ChaseTable, Meter, Mismatch, TerminationCertificate, Value, Witness,
    proof_size,
};

use crate::triggers::{Fired, Firing};

/// Writes a step for each fact, in the order of the facts, and one for
/// each firing before its first head.
pub(crate) fn build(
    question: Option<Digest>,
    instance: &Instance<'_>,
    fired: &Fired,
    certificate: &TerminationCertificate,
    meter: &mut dyn Meter,
) -> Result<Chase, Halt> {
    let fault = Halt::Failed(Mismatch::Length);
    let named = fired.witnesses.iter();
    let named = named.map(|witness| 1 + witness.frontier.len());
    let copied = named.sum::<usize>().saturating_add(certificate.entries());
    // A triple term is an entry with its three parts.
    #[cfg(feature = "construction-exercise")]
    let copied = copied.saturating_add(instance.quoted().len().saturating_mul(4));
    meter.reserve(copied as u64)?;
    // The digests are those of the question, the program and the source.
    let digests = 2 + u64::from(question.is_some());
    meter.hold(Quantity::ProofBytes, proof_size(copied as u64, digests))?;
    let boxed = fired.witnesses.iter().map(Witness::boxed);
    let boxed = boxed.fold(certificate.memory(), u64::saturating_add);
    let mut memory = Scratch::default();
    memory.hold(boxed, meter)?;
    memory.hold(bytes_of::<Witness>(fired.witnesses.len()), meter)?;
    #[cfg(feature = "construction-exercise")]
    let quoted = parts(instance, &mut memory, meter)?;
    let grounds = instance.grounds(meter)?;
    let most = grounds.len().saturating_add(fired.triggers.len());
    let listed = bytes_of::<ChaseStep>(most);
    let listed = listed.saturating_add(bytes_of::<u32>(grounds.len()));
    let listed = listed.saturating_add(bytes_of::<Option<u32>>(fired.triggers.len()));
    memory.hold(listed, meter)?;
    let mut steps = Steps {
        instance,
        listed: Vec::with_capacity(most),
        places: Vec::with_capacity(grounds.len()),
        memory,
    };
    let mut firings: Vec<Option<u32>> = vec![None; fired.triggers.len()];
    let read = bytes_of::<Ground<'_>>(grounds.capacity());
    for ground in grounds {
        let step = match ground {
            Ground::Claim(claim) => ChaseStep::Claim(claim),
            Ground::Rule {
                rule,
                substitution,
                premises,
            } => ChaseStep::Rule {
                rule,
                substitution: steps.values(substitution, meter)?,
                premises: steps.premises(premises, meter)?,
            },
            Ground::Given(number) => {
                let &(place, atom) = fired.heads.get(number).ok_or(fault)?;
                let firing = firings.get_mut(place).ok_or(fault)?;
                let trigger = if let Some(step) = *firing {
                    step
                } else {
                    let trigger = fired.triggers.get(place).ok_or(fault)?;
                    *firing.insert(steps.fire(trigger, meter)?)
                };
                ChaseStep::Head { trigger, atom }
            }
        };
        let place = steps.push(step, meter)?;
        steps.places.push(place);
    }
    meter.release(Quantity::Memory, read);
    let Steps {
        listed, mut memory, ..
    } = steps;
    if listed.len() < most {
        // The list moves to a space of its own length.
        memory.hold(bytes_of::<ChaseStep>(listed.len()), meter)?;
    }
    let steps = listed.into();
    let tables = instance.tables(meter)?;
    let rows = tables.iter().map(ChaseTable::memory);
    let rows = rows.fold(bytes_of::<ChaseTable>(tables.len()), u64::saturating_add);
    let chase = Chase {
        question,
        certificate: certificate.clone(),
        witnesses: fired.witnesses.as_slice().into(),
        #[cfg(feature = "construction-exercise")]
        quoted: quoted.into(),
        steps,
        tables,
    };
    // The tables are held apart.
    memory.keep(0, chase.memory().saturating_sub(rows), meter);
    Ok(chase)
}

/// The parts of each triple term that a rule built, in the order of the list.
#[cfg(feature = "construction-exercise")]
fn parts(
    instance: &Instance<'_>,
    memory: &mut Scratch,
    meter: &mut dyn Meter,
) -> Result<Vec<[Value; 3]>, Halt> {
    memory.hold(bytes_of::<[Value; 3]>(instance.quoted().len()), meter)?;
    listed(instance.quoted().iter().map(|&(_, parts)| {
        let [subject, predicate, object] = parts;
        Ok([
            instance.value(subject)?,
            instance.value(predicate)?,
            instance.value(object)?,
        ])
    }))
}

/// The steps written so far.
struct Steps<'a> {
    instance: &'a Instance<'a>,
    listed: Vec<ChaseStep>,
    /// The step of each fact.
    places: Vec<u32>,
    memory: Scratch,
}

impl Steps<'_> {
    fn push(&mut self, step: ChaseStep, meter: &mut dyn Meter) -> Result<u32, Halt> {
        meter.reserve(1)?;
        meter.hold(Quantity::ProofBytes, proof_size(1, 0))?;
        let place = u32::try_from(self.listed.len());
        self.listed.push(step);
        place.map_err(|_overflow| Halt::Failed(Mismatch::Length))
    }

    fn fire(&mut self, trigger: &Firing, meter: &mut dyn Meter) -> Result<u32, Halt> {
        let created = trigger.witnesses.len() as u64;
        meter.reserve(created)?;
        meter.hold(Quantity::ProofBytes, proof_size(created, 0))?;
        let size = bytes_of::<u32>(trigger.witnesses.len());
        self.memory.hold(size, meter)?;
        let witness = |&id: &u32| match self.instance.value(id)? {
            Value::Witness(witness) => Ok(witness),
            Value::Constant(_) => Err(Halt::Failed(Mismatch::Length)),
            #[cfg(feature = "construction-exercise")]
            Value::Quoted(_) => Err(Halt::Failed(Mismatch::Length)),
        };
        let witnesses = listed(trigger.witnesses.iter().map(witness))?;
        let step = ChaseStep::Trigger {
            rule: trigger.rule,
            witnesses: witnesses.into(),
            substitution: self.values(&trigger.substitution, meter)?,
            premises: self.premises(&trigger.premises, meter)?,
        };
        self.push(step, meter)
    }

    fn values(&mut self, ids: &[u32], meter: &mut dyn Meter) -> Result<Box<[Value]>, Halt> {
        meter.reserve(ids.len() as u64)?;
        meter.hold(Quantity::ProofBytes, proof_size(ids.len() as u64, 0))?;
        self.memory.hold(bytes_of::<Value>(ids.len()), meter)?;
        let values = listed(ids.iter().map(|&id| self.instance.value(id)))?;
        Ok(values.into())
    }

    fn premises(&mut self, facts: &[usize], meter: &mut dyn Meter) -> Result<Box<[u32]>, Halt> {
        meter.reserve(facts.len() as u64)?;
        meter.hold(Quantity::ProofBytes, proof_size(facts.len() as u64, 0))?;
        self.memory.hold(bytes_of::<u32>(facts.len()), meter)?;
        let fault = Halt::Failed(Mismatch::Length);
        let place = |&fact: &usize| self.places.get(fact).copied().ok_or(fault);
        Ok(listed(facts.iter().map(place))?.into())
    }
}
