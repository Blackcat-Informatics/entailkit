// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The triggers of a pass: which are active, and what their firing adds.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::Digest;
use entailkit_datalog::{Halt, Instance, Pattern, spend};
use entailkit_evidence::{Meter, Mismatch, Unsupported, Witness, witness_identity};
use entailkit_ir::PreparedTheory;
use entailkit_relations::{Probe, Records, Run, Slot, Solutions};

/// An existential rule read for the chase.
pub(crate) struct Law {
    /// The position of the rule in the theory.
    pub(crate) rule: u32,
    identity: Digest,
    /// The number of variables, the universal ones first.
    width: usize,
    universals: usize,
    /// The universal variables that the head uses, ascending.
    frontier: Vec<u32>,
    body: Vec<Pattern>,
    head: Vec<Pattern>,
}

/// Reads the existential rules in the order of their identities. Rules of
/// one identity are one rule, and the first position names it.
pub(crate) fn laws(
    theory: &PreparedTheory,
    instance: &Instance<'_>,
    meter: &mut dyn Meter,
) -> Result<Vec<Law>, Halt> {
    let mut found = BTreeMap::new();
    for (position, rule) in (0_u32..).zip(theory.rules()) {
        meter.reserve(1)?;
        if rule.existentials == 0 || found.contains_key(&rule.identity) {
            continue;
        }
        let width = rule.variables.len();
        let mut read = |atoms: &[_]| -> Result<Vec<Pattern>, Halt> {
            let atoms = atoms.iter();
            atoms
                .map(|atom| instance.pattern(atom, width, meter))
                .collect()
        };
        let (body, head) = (read(&rule.body)?, read(&rule.head)?);
        let (bound, used) = (variables(&body), variables(&head));
        let universals = rule.universals();
        if let Some(variable) = (0..universals).find(|variable| !bound.contains(variable)) {
            let rule = position;
            return Err(Unsupported::Variable { rule, variable }.into());
        }
        let law = Law {
            rule: position,
            identity: rule.identity,
            width,
            universals: usize::try_from(universals).unwrap_or(width),
            frontier: used.range(..universals).copied().collect(),
            body,
            head,
        };
        found.insert(rule.identity, law);
    }
    Ok(found.into_values().collect())
}

/// The variables of some atoms.
fn variables(atoms: &[Pattern]) -> BTreeSet<u32> {
    let slots = atoms.iter().flat_map(Pattern::slots);
    let variable = |slot: &Slot<u32>| match *slot {
        Slot::Constant(_) => None,
        Slot::Variable(variable) => Some(variable),
    };
    slots.filter_map(variable).collect()
}

/// A trigger that is active in the instance of a pass, with one way its
/// body holds.
pub(crate) struct Trigger<'a> {
    pub(crate) law: &'a Law,
    /// The id of the value of each universal variable.
    pub(crate) substitution: Box<[u32]>,
    /// The number of the fact each body literal reads.
    pub(crate) premises: Box<[usize]>,
    /// The id of the witness of each existential variable.
    pub(crate) witnesses: Vec<u32>,
}

impl Trigger<'_> {
    /// The id of the value of a variable.
    fn value(&self, variable: u32) -> Option<u32> {
        let place = usize::try_from(variable).ok()?;
        let values = self.substitution.iter().chain(&self.witnesses);
        values.copied().nth(place)
    }

    /// The ids of the frontier.
    fn frontier(&self) -> Result<Vec<u32>, Halt> {
        let variables = self.law.frontier.iter();
        let values = variables.map(|&variable| self.value(variable));
        let values: Option<_> = values.collect();
        values.ok_or(Halt::Failed(Mismatch::Length))
    }
}

/// One way a body holds: the ids of the universal variables and the number
/// of the fact each literal reads.
type Way = (Box<[u32]>, Box<[usize]>);

/// The ways a body holds, over several batches. One number names a way
/// across all of them.
struct Matches<'a> {
    batches: Vec<(u64, Probe<'a>)>,
}

impl Matches<'_> {
    /// The universal values and the facts of one way.
    fn read(&mut self, law: &Law, number: u64, meter: &mut dyn Meter) -> Result<Way, Halt> {
        let fault = Halt::Failed(Mismatch::Length);
        let after = self.batches.partition_point(|&(first, _)| first <= number);
        let batch = after.checked_sub(1).and_then(|at| self.batches.get_mut(at));
        let (first, probe) = batch.ok_or(fault)?;
        let at = number.saturating_sub(*first);
        meter.reserve((law.universals as u64).saturating_add(law.body.len() as u64))?;
        let mut substitution = Vec::with_capacity(law.universals);
        for (variable, _) in (0_u32..).zip(0..law.universals) {
            let value = probe.value(variable, at, &mut spend(meter))?;
            substitution.push(value.ok_or(fault)?);
        }
        let mut premises = Vec::with_capacity(law.body.len());
        for literal in 0..law.body.len() {
            let fact = probe.fact(literal, at, &mut spend(meter))?;
            let fact = fact.and_then(|fact| usize::try_from(fact).ok());
            premises.push(fact.ok_or(fault)?);
        }
        Ok((substitution.into(), premises.into()))
    }
}

impl Law {
    /// Adds the active triggers of the rule in a closed instance, in the
    /// order of their frontiers.
    ///
    /// Only the ways the body holds that read a row of the last pass are
    /// tested. A trigger of an earlier pass is satisfied: it was then, or it
    /// fired, and no row is ever removed.
    pub(crate) fn active<'a>(
        &'a self,
        instance: &mut Instance<'_>,
        active: &mut Vec<Trigger<'a>>,
        meter: &mut dyn Meter,
    ) -> Result<(), Halt> {
        // A batch is of the width of the rule, which is reserved with it.
        let batches = instance.matches(&self.body, self.width, meter)?;
        if batches.is_empty() {
            return Ok(());
        }
        let shared = self.frontier.iter().copied().map(Slot::Variable);
        let shared: Vec<Slot<u32>> = shared.collect();
        let mut records = Records::new(shared.len());
        let mut matches = Matches {
            batches: Vec::with_capacity(batches.len()),
        };
        for batch in &batches {
            matches.batches.push((records.len(), batch.probe()));
            records.extend(batch, &shared, &mut spend(meter))?;
        }
        let sorted = records.sort(&mut spend(meter))?;
        let (run, kept) = {
            let fault = Halt::Failed(Mismatch::Length);
            let mut first = |group: &[u64], _: &mut _| group.first().copied().ok_or(fault);
            sorted.run(&[], 0, &mut first, &mut spend(meter))?
        };
        let satisfied = self.satisfied(instance, &shared, &run, kept.len(), meter)?;
        for (number, _) in kept.iter().zip(satisfied).filter(|&(_, held)| !held) {
            let (substitution, premises) = matches.read(self, *number, meter)?;
            active.push(Trigger {
                law: self,
                substitution,
                premises,
                witnesses: Vec::new(),
            });
        }
        Ok(())
    }

    /// Whether each frontier of a run has values of the existential
    /// variables under which every head atom is a row.
    fn satisfied(
        &self,
        instance: &Instance<'_>,
        shared: &[Slot<u32>],
        run: &Run,
        frontiers: usize,
        meter: &mut dyn Meter,
    ) -> Result<Vec<bool>, Halt> {
        meter.reserve(1_u64.saturating_add(self.width as u64))?;
        let start = Solutions::start(self.width);
        let mut solutions = start.extend(shared, &[run], &mut spend(meter))?;
        for atom in &self.head {
            if solutions.is_empty() {
                break;
            }
            solutions = instance.extend(&solutions, atom, meter)?;
        }
        meter.reserve(frontiers as u64)?;
        let mut satisfied = vec![false; frontiers];
        let mut probe = solutions.probe();
        for at in 0..solutions.len() as u64 {
            let frontier = probe.fact(0, at, &mut spend(meter))?;
            let place = frontier.and_then(|place| usize::try_from(place).ok());
            if let Some(held) = place.and_then(|place| satisfied.get_mut(place)) {
                *held = true;
            }
        }
        Ok(satisfied)
    }
}

/// A trigger that fired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Firing {
    /// The position of the rule in the theory.
    pub(crate) rule: u32,
    /// The id of the value of each universal variable.
    pub(crate) substitution: Box<[u32]>,
    /// The number of the fact each body literal reads.
    pub(crate) premises: Box<[usize]>,
    /// The id of the witness of each existential variable.
    pub(crate) witnesses: Box<[u32]>,
}

/// Everything that fired so far.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Fired {
    /// The witnesses in the order of their ids.
    pub(crate) witnesses: Vec<Witness>,
    pub(crate) triggers: Vec<Firing>,
    /// The trigger and the head atom of each row given to the instance.
    pub(crate) heads: Vec<(usize, u32)>,
}

impl Fired {
    /// Creates the witnesses of the active triggers and adds the heads as
    /// the rows of the next pass, all in one step. A refused reservation
    /// leaves the record and the instance as they were.
    ///
    /// The witnesses of one pass get their ids in the order of their
    /// identities, so an id follows the content of the theory.
    pub(crate) fn fire(
        &mut self,
        mut active: Vec<Trigger<'_>>,
        instance: &mut Instance<'_>,
        meter: &mut dyn Meter,
    ) -> Result<(), Halt> {
        let fault = Halt::Failed(Mismatch::Length);
        let mut created = Vec::new();
        for (place, trigger) in active.iter().enumerate() {
            let frontier = trigger.frontier()?;
            let law = trigger.law;
            for (variable, _) in (0_u32..).zip(law.universals..law.width) {
                meter.reserve(2_u64.saturating_add(frontier.len() as u64))?;
                let digests = frontier.iter().map(|&id| instance.identity(id));
                let digests: Vec<Digest> = digests.collect::<Result<_, _>>()?;
                let identity = witness_identity(&law.identity, variable, &digests);
                created.push((identity, place, variable));
            }
        }
        created.sort_unstable();
        let identities: Vec<Digest> = created.iter().map(|&(identity, ..)| identity).collect();
        let first = instance.next()?;
        let mut witnesses = Vec::with_capacity(created.len());
        let mut ids = BTreeMap::new();
        for (id, &(_, place, variable)) in (first..).zip(&created) {
            let trigger = active.get(place).ok_or(fault)?;
            let values = trigger.frontier()?;
            let values = values.iter().map(|&id| instance.value(id));
            witnesses.push(Witness {
                rule: trigger.law.rule,
                variable,
                frontier: values.collect::<Result<_, _>>()?,
            });
            ids.insert((place, variable), id);
        }
        for ((place, _), id) in ids {
            let trigger = active.get_mut(place).ok_or(fault)?;
            trigger.witnesses.push(id);
        }
        let mut rows = Vec::new();
        let mut heads = Vec::new();
        for (place, trigger) in (self.triggers.len()..).zip(&active) {
            for (atom, pattern) in (0_u32..).zip(&trigger.law.head) {
                meter.reserve(1_u64.saturating_add(pattern.slots().len() as u64))?;
                let row = pattern.bound(|variable| trigger.value(variable)).row();
                rows.push((pattern, row.ok_or(fault)?));
                heads.push((place, atom));
            }
        }
        instance.add(&identities, &rows, meter)?;
        self.witnesses.append(&mut witnesses);
        self.heads.append(&mut heads);
        self.triggers
            .extend(active.into_iter().map(|trigger| Firing {
                rule: trigger.law.rule,
                substitution: trigger.substitution,
                premises: trigger.premises,
                witnesses: trigger.witnesses.into(),
            }));
        meter.applied();
        Ok(())
    }
}
