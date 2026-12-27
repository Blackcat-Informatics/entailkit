// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The proposal of a completed chase.

use alloc::boxed::Box;
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{Digest, Quantity};
use entailkit_datalog::{Ground, Halt, Instance};
use entailkit_evidence::{
    Chase, ChaseStep, Meter, Mismatch, TerminationCertificate, Value, proof_size,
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
    meter.reserve(copied as u64)?;
    // The digests are those of the question, the program and the source.
    let digests = 2 + u64::from(question.is_some());
    meter.hold(Quantity::ProofBytes, proof_size(copied as u64, digests))?;
    let mut steps = Steps {
        instance,
        listed: Vec::new(),
        places: Vec::new(),
    };
    let mut firings: Vec<Option<u32>> = vec![None; fired.triggers.len()];
    for ground in instance.grounds(meter)? {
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
    let steps = steps.listed.into();
    Ok(Chase {
        question,
        certificate: certificate.clone(),
        witnesses: fired.witnesses.as_slice().into(),
        steps,
        tables: instance.tables(meter)?,
    })
}

/// The steps written so far.
struct Steps<'a> {
    instance: &'a Instance<'a>,
    listed: Vec<ChaseStep>,
    /// The step of each fact.
    places: Vec<u32>,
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
        let witness = |&id: &u32| match self.instance.value(id)? {
            Value::Witness(witness) => Ok(witness),
            Value::Constant(_) => Err(Halt::Failed(Mismatch::Length)),
        };
        let witnesses = trigger.witnesses.iter().map(witness);
        let step = ChaseStep::Trigger {
            rule: trigger.rule,
            witnesses: witnesses.collect::<Result<_, Halt>>()?,
            substitution: self.values(&trigger.substitution, meter)?,
            premises: self.premises(&trigger.premises, meter)?,
        };
        self.push(step, meter)
    }

    fn values(&self, ids: &[u32], meter: &mut dyn Meter) -> Result<Box<[Value]>, Halt> {
        meter.reserve(ids.len() as u64)?;
        meter.hold(Quantity::ProofBytes, proof_size(ids.len() as u64, 0))?;
        ids.iter().map(|&id| self.instance.value(id)).collect()
    }

    fn premises(&self, facts: &[usize], meter: &mut dyn Meter) -> Result<Box<[u32]>, Halt> {
        meter.reserve(facts.len() as u64)?;
        meter.hold(Quantity::ProofBytes, proof_size(facts.len() as u64, 0))?;
        let place = |&fact: &usize| self.places.get(fact).copied();
        let premises: Option<_> = facts.iter().map(place).collect();
        premises.ok_or(Halt::Failed(Mismatch::Length))
    }
}
