// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The triggers of a pass: which are active, and what their firing adds.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{
    Digest, Quantity, Scratch, bytes_of, gather_bytes, grow, listed, lists_bytes, map_bytes, total,
};
#[cfg(feature = "construction-exercise")]
use entailkit_datalog::Construction;
use entailkit_datalog::{Halt, Instance, Pattern};
#[cfg(feature = "construction-exercise")]
use entailkit_evidence::quoted_identity;
use entailkit_evidence::{Meter, Mismatch, Unsupported, Value, Witness, witness_identity};
use entailkit_ir::PreparedTheory;
#[cfg(feature = "construction-exercise")]
use entailkit_ir::Rule;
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
    /// The triple terms that the head builds. The head holds each as a
    /// variable after those of the rule.
    #[cfg(feature = "construction-exercise")]
    built: Vec<Construction>,
}

/// Reads the existential rules in the order of their identities. Rules of
/// one identity are one rule, and the first position names it.
pub(crate) fn laws(
    theory: &PreparedTheory,
    instance: &mut Instance<'_>,
    memory: &mut Scratch,
    meter: &mut dyn Meter,
) -> Result<Vec<Law>, Halt> {
    let mut found = BTreeMap::new();
    for (position, rule) in (0_u32..).zip(theory.rules()) {
        meter.reserve(1)?;
        #[cfg(feature = "construction-exercise")]
        if rule.definite_head().is_some() || found.contains_key(&rule.identity) {
            continue;
        }
        #[cfg(not(feature = "construction-exercise"))]
        if rule.existentials == 0 || found.contains_key(&rule.identity) {
            continue;
        }
        let width = rule.variables.len();
        memory.enter::<(Digest, Law), _>(found.len(), meter)?;
        let atoms = rule.body.len().saturating_add(rule.head.len());
        memory.hold(bytes_of::<Pattern>(atoms), meter)?;
        let mut read = |atoms: &[_]| -> Result<Vec<Pattern>, Halt> {
            let mut read = Vec::with_capacity(atoms.len());
            for atom in atoms {
                read.push(instance.pattern(atom, width, meter)?);
            }
            Ok(read)
        };
        #[cfg(not(feature = "construction-exercise"))]
        let (body, head) = (read(&rule.body)?, read(&rule.head)?);
        #[cfg(feature = "construction-exercise")]
        let body = read(&rule.body)?;
        #[cfg(feature = "construction-exercise")]
        let (head, built) = if rule.constructions == 0 {
            (read(&rule.head)?, Vec::new())
        } else {
            building(rule, instance, memory, meter)?
        };
        // The variables of the body, those of the head and the frontier.
        let slots = body.iter().chain(&head).map(|atom| atom.slots().len());
        let sets = gather_bytes::<u32>(slots.sum()).saturating_mul(2);
        let listed = lists_bytes::<u32>(1, width);
        memory.hold(sets.saturating_add(listed), meter)?;
        let (bound, used) = (variables(&body), variables(&head));
        #[cfg(feature = "construction-exercise")]
        let used = parted(used, &built, memory, meter)?;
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
            #[cfg(feature = "construction-exercise")]
            built,
        };
        found.insert(rule.identity, law);
    }
    memory.hold(bytes_of::<Law>(found.len()), meter)?;
    let mut laws = Vec::with_capacity(found.len());
    laws.extend(found.into_values());
    Ok(laws)
}

/// Reads the head of a rule that builds triple terms, with those.
#[cfg(feature = "construction-exercise")]
fn building(
    rule: &Rule,
    instance: &mut Instance<'_>,
    memory: &mut Scratch,
    meter: &mut dyn Meter,
) -> Result<(Vec<Pattern>, Vec<Construction>), Halt> {
    let mut head = Vec::with_capacity(rule.head.len());
    let mut built = Vec::new();
    for atom in &rule.head {
        let (pattern, constructions) = instance.head(atom, rule.variables.len(), meter)?;
        head.push(pattern);
        memory.grow(&mut built, constructions.len(), meter)?;
        built.extend(constructions);
    }
    Ok((head, built))
}

/// Adds the variables that some triple terms are made of to those of a head.
#[cfg(feature = "construction-exercise")]
fn parted(
    mut used: BTreeSet<u32>,
    built: &[Construction],
    memory: &mut Scratch,
    meter: &mut dyn Meter,
) -> Result<BTreeSet<u32>, Halt> {
    let parts = built.len().saturating_mul(3);
    memory.hold(gather_bytes::<u32>(parts).saturating_mul(2), meter)?;
    used.extend(built.iter().flatten().filter_map(|slot| match *slot {
        Slot::Constant(_) => None,
        Slot::Variable(variable) => Some(variable),
    }));
    Ok(used)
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
    /// The id of each triple term that the head builds.
    #[cfg(feature = "construction-exercise")]
    built: Vec<u32>,
}

impl Trigger<'_> {
    /// The id of the value of a variable.
    fn value(&self, variable: u32) -> Option<u32> {
        let place = usize::try_from(variable).ok()?;
        let values = self.substitution.iter().chain(&self.witnesses);
        #[cfg(feature = "construction-exercise")]
        let values = values.chain(&self.built);
        values.copied().nth(place)
    }

    /// The ids of the parts of a triple term that the head builds.
    #[cfg(feature = "construction-exercise")]
    fn parts(&self, [subject, predicate, object]: Construction) -> Option<[u32; 3]> {
        let id = |slot| match slot {
            Slot::Constant(id) => Some(id),
            Slot::Variable(variable) => self.value(variable),
        };
        Some([id(subject)?, id(predicate)?, id(object)?])
    }

    /// The ids of the frontier.
    fn frontier(&self) -> Result<Vec<u32>, Halt> {
        let variables = self.law.frontier.iter();
        let fault = Halt::Failed(Mismatch::Length);
        listed(variables.map(|&variable| self.value(variable).ok_or(fault)))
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
            let value = probe.value(variable, at, meter)?;
            substitution.push(value.ok_or(fault)?);
        }
        let mut premises = Vec::with_capacity(law.body.len());
        for literal in 0..law.body.len() {
            let fact = probe.fact(literal, at, meter)?;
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
        let solved = bytes_of::<Solutions>(batches.capacity());
        if batches.is_empty() {
            meter.release(Quantity::Memory, solved);
            return Ok(());
        }
        let mut scratch = Scratch::default();
        let probed = bytes_of::<(u64, Probe<'_>, Solutions)>(batches.len());
        let listed = bytes_of::<Slot<u32>>(self.frontier.len());
        scratch.hold(probed.saturating_add(listed), meter)?;
        let shared = self.frontier.iter().copied().map(Slot::Variable);
        let shared: Vec<Slot<u32>> = shared.collect();
        let mut records = Records::new(shared.len());
        let mut matches = Matches {
            batches: Vec::with_capacity(batches.len()),
        };
        for batch in &batches {
            let probe = batch.probe(meter)?;
            matches.batches.push((records.len(), probe));
            records.extend(batch, &shared, meter)?;
        }
        let sorted = records.sort(meter)?;
        let (run, kept) = {
            let fault = Halt::Failed(Mismatch::Length);
            let mut first = |group: &[u64], _: &mut _| group.first().copied().ok_or(fault);
            sorted.run(&[], 0, &mut first, meter)?
        };
        scratch.hold(bytes_of::<bool>(kept.len()), meter)?;
        let mut satisfied = vec![false; kept.len()];
        self.satisfied(instance, &shared, &run, &mut satisfied, meter)?;
        meter.release(Quantity::Memory, sorted.memory() + run.memory());
        drop((sorted, run));
        let new = satisfied.iter().filter(|&&held| !held).count();
        grow(active, new, meter)?;
        let boxed = bytes_of::<u32>(self.width) + bytes_of::<usize>(self.body.len());
        meter.hold(Quantity::Memory, boxed.saturating_mul(new as u64))?;
        for (number, _) in kept.iter().zip(satisfied).filter(|&(_, held)| !held) {
            let (substitution, premises) = matches.read(self, *number, meter)?;
            active.push(Trigger {
                law: self,
                substitution,
                premises,
                witnesses: Vec::with_capacity(self.width.saturating_sub(self.universals)),
                #[cfg(feature = "construction-exercise")]
                built: Vec::new(),
            });
        }
        let listed = solved.saturating_add(bytes_of::<u64>(kept.capacity()));
        let read = batches.iter();
        let read = read.fold(listed, |sum, batch| sum + batch.memory());
        meter.release(Quantity::Memory, read);
        scratch.end(meter);
        Ok(())
    }

    /// Marks each frontier of a run that has values of the existential
    /// variables under which every head atom is a row. There is one mark for
    /// each frontier.
    fn satisfied(
        &self,
        instance: &Instance<'_>,
        shared: &[Slot<u32>],
        run: &Run,
        satisfied: &mut [bool],
        meter: &mut dyn Meter,
    ) -> Result<(), Halt> {
        meter.reserve(1)?;
        #[cfg(feature = "construction-exercise")]
        let start = Solutions::start(self.width.saturating_add(self.built.len()), meter)?;
        #[cfg(not(feature = "construction-exercise"))]
        let start = Solutions::start(self.width, meter)?;
        let mut solutions = start.extend(shared, &[run], meter)?;
        let bytes = start.memory();
        drop(start);
        meter.release(Quantity::Memory, bytes);
        // A triple term that has no id is in no row. A part that is a new
        // variable takes its value from each triple term that has the others.
        #[cfg(feature = "construction-exercise")]
        for (variable, &parts) in (0_u32..).zip(&self.built) {
            if solutions.is_empty() {
                break;
            }
            let first = u32::try_from(self.width).unwrap_or(u32::MAX);
            let variable = first.saturating_add(variable);
            let next = instance.construct(&solutions, parts, variable, meter)?;
            meter.release(Quantity::Memory, solutions.memory());
            solutions = next;
        }
        for atom in &self.head {
            if solutions.is_empty() {
                break;
            }
            let next = instance.extend(&solutions, atom, meter)?;
            meter.release(Quantity::Memory, solutions.memory());
            solutions = next;
        }
        meter.reserve(satisfied.len() as u64)?;
        let mut probe = solutions.probe(meter)?;
        for at in 0..solutions.len() as u64 {
            let frontier = probe.fact(0, at, meter)?;
            let place = frontier.and_then(|place| usize::try_from(place).ok());
            if let Some(held) = place.and_then(|place| satisfied.get_mut(place)) {
                *held = true;
            }
        }
        meter.release(Quantity::Memory, solutions.memory());
        Ok(())
    }
}

/// A trigger that fired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Firing {
    /// The position of the rule in the theory.
    pub rule: u32,
    /// The id of the value of each universal variable.
    pub substitution: Box<[u32]>,
    /// The number of the fact each body literal reads.
    pub premises: Box<[usize]>,
    /// The id of the witness of each existential variable.
    pub witnesses: Box<[u32]>,
}

/// Everything that fired so far.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Fired {
    /// The witnesses in the order of their ids.
    pub(crate) witnesses: Vec<Witness>,
    pub(crate) triggers: Vec<Firing>,
    /// The trigger and the head atom of each row given to the instance.
    pub(crate) heads: Vec<(usize, u32)>,
    /// The bytes that the witnesses and the triggers box.
    boxed: u64,
}

impl Fired {
    /// The bytes the record requests besides itself.
    pub(crate) fn memory(&self) -> u64 {
        let witnesses = bytes_of::<Witness>(self.witnesses.capacity());
        let triggers = bytes_of::<Firing>(self.triggers.capacity());
        let heads = bytes_of::<(usize, u32)>(self.heads.capacity());
        witnesses + triggers + heads + self.boxed
    }

    /// Reserves the memory of what a pass adds and of the lists it is made
    /// from.
    fn room(
        &mut self,
        active: &[Trigger<'_>],
        scratch: &mut Scratch,
        meter: &mut dyn Meter,
    ) -> Result<Room, Halt> {
        let laws = active.iter().map(|trigger| trigger.law);
        // One law counts once for each of its triggers.
        let fault = Halt::Failed(Mismatch::Length);
        let new = total(laws.clone().map(|law| law.width - law.universals)).ok_or(fault)?;
        let given = total(laws.clone().map(|law| law.head.len())).ok_or(fault)?;
        let widest = laws
            .clone()
            .map(|law| law.frontier.len())
            .max()
            .unwrap_or(0);
        let made = bytes_of::<((Digest, usize, u32), Digest)>(new);
        let named = map_bytes::<((usize, u32), u32)>(new);
        scratch.hold(made.saturating_add(named), meter)?;
        scratch.hold(bytes_of::<(Digest, u32)>(widest), meter)?;
        let frontiers = laws.clone().map(|law| {
            let values = bytes_of::<Value>(law.frontier.len());
            values.saturating_mul((law.width - law.universals) as u64)
        });
        let boxed = frontiers.fold(0, u64::saturating_add);
        meter.hold(Quantity::Memory, boxed)?;
        grow(&mut self.witnesses, new, meter)?;
        grow(&mut self.heads, given, meter)?;
        grow(&mut self.triggers, active.len(), meter)?;
        let rows = laws.flat_map(|law| &law.head);
        let rows = rows.map(|atom| bytes_of::<u32>(atom.slots().len()));
        let rows = rows.fold(
            bytes_of::<(&Pattern, Box<[u32]>)>(given),
            u64::saturating_add,
        );
        scratch.hold(rows, meter)?;
        // The atom with its values, one at a time.
        let atoms = active.iter().flat_map(|trigger| &trigger.law.head);
        let longest = atoms.map(|atom| atom.slots().len()).max().unwrap_or(0);
        scratch.hold(bytes_of::<Slot<u32>>(longest), meter)?;
        scratch.hold(bytes_of::<(usize, u32)>(given), meter)?;
        scratch.hold(bytes_of::<Witness>(new), meter)?;
        Ok(Room { new, given, boxed })
    }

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
        let mut scratch = Scratch::default();
        let Room { new, given, boxed } = self.room(&active, &mut scratch, meter)?;
        let mut created = create(&active, new, instance, meter)?;
        created.sort_unstable();
        let identities: Vec<Digest> = created.iter().map(|&(identity, ..)| identity).collect();
        let first = instance.next()?;
        let mut witnesses = Vec::with_capacity(created.len());
        let mut ids = BTreeMap::new();
        for (id, &(_, place, variable)) in (first..).zip(&created) {
            let trigger = active.get(place).ok_or(fault)?;
            let values = trigger.frontier()?;
            let values = listed(values.iter().map(|&id| instance.value(id)))?;
            witnesses.push(Witness {
                rule: trigger.law.rule,
                variable,
                frontier: values.into(),
            });
            ids.insert((place, variable), id);
        }
        for ((place, _), id) in ids {
            let trigger = active.get_mut(place).ok_or(fault)?;
            trigger.witnesses.push(id);
        }
        #[cfg(feature = "construction-exercise")]
        let (identities, quoted) = {
            let number = u32::try_from(created.len()).map_err(|_overflow| fault)?;
            let next = first.checked_add(number).ok_or(fault)?;
            let mut identities = identities;
            let ids = &mut identities;
            let quoted = build(&mut active, next, ids, instance, &mut scratch, meter)?;
            (identities, quoted)
        };
        let mut rows = Vec::with_capacity(given);
        let mut heads = Vec::with_capacity(given);
        for (place, trigger) in (self.triggers.len()..).zip(&active) {
            for (atom, pattern) in (0_u32..).zip(&trigger.law.head) {
                meter.reserve(1_u64.saturating_add(pattern.slots().len() as u64))?;
                let row = pattern.bound(|variable| trigger.value(variable)).row();
                rows.push((pattern, row.ok_or(fault)?));
                heads.push((place, atom));
            }
        }
        #[cfg(feature = "construction-exercise")]
        instance.add_built(&identities, &quoted, &rows, meter)?;
        #[cfg(not(feature = "construction-exercise"))]
        instance.add(&identities, &rows, meter)?;
        let fired = active.iter().map(|trigger| {
            let values = trigger
                .law
                .width
                .saturating_add(trigger.witnesses.capacity());
            let values = values.saturating_sub(trigger.witnesses.len());
            bytes_of::<u32>(values) + bytes_of::<usize>(trigger.premises.len())
        });
        self.boxed = fired.fold(self.boxed.saturating_add(boxed), u64::saturating_add);
        let listed = bytes_of::<Trigger<'_>>(active.capacity());
        self.witnesses.append(&mut witnesses);
        self.heads.append(&mut heads);
        self.triggers
            .extend(active.into_iter().map(|trigger| Firing {
                rule: trigger.law.rule,
                substitution: trigger.substitution,
                premises: trigger.premises,
                witnesses: trigger.witnesses.into(),
            }));
        meter.release(Quantity::Memory, listed);
        scratch.end(meter);
        meter.applied();
        Ok(())
    }
}

/// Gives each active trigger the ids of the triple terms its head builds.
/// One that has an id keeps it. The others get theirs from `next` on, in the
/// order of their identities, which are added to the list. Returns the new
/// ones. Each rests on values of earlier passes and on the witnesses that the
/// list opens with.
#[cfg(feature = "construction-exercise")]
fn build(
    active: &mut [Trigger<'_>],
    next: u32,
    identities: &mut Vec<Digest>,
    instance: &Instance<'_>,
    scratch: &mut Scratch,
    meter: &mut dyn Meter,
) -> Result<Vec<(u32, [u32; 3])>, Halt> {
    let fault = Halt::Failed(Mismatch::Length);
    let number = total(active.iter().map(|trigger| trigger.law.built.len())).ok_or(fault)?;
    if number == 0 {
        return Ok(Vec::new());
    }
    let known = instance.structured();
    meter.reserve((known as u64).saturating_add((number as u64).saturating_mul(4)))?;
    let entries = known.saturating_add(number);
    let mapped = map_bytes::<([u32; 3], u32)>(entries);
    let ordered = map_bytes::<(Digest, [u32; 3])>(number);
    let listed = bytes_of::<(u32, (u32, [u32; 3]), Digest)>(number);
    scratch.hold(mapped.saturating_add(ordered), meter)?;
    // The list of identities can move to a space of its new length.
    let moved = bytes_of::<Digest>(identities.len()).saturating_add(listed);
    scratch.hold(moved, meter)?;
    let created = identities.len();
    let first = u32::try_from(created)
        .ok()
        .and_then(|new| next.checked_sub(new));
    let first = first.ok_or(fault)?;
    let identity = |id: u32| {
        let Some(place) = id.checked_sub(first) else {
            return instance.identity(id);
        };
        let place = usize::try_from(place).ok();
        let held = place.and_then(|place| identities.get(place));
        held.copied().ok_or(fault)
    };
    let structures = instance.structures();
    let mut ids: BTreeMap<[u32; 3], u32> = structures.map(|(id, parts)| (parts, id)).collect();
    let mut new = BTreeMap::new();
    for trigger in active.iter() {
        for &construction in &trigger.law.built {
            let parts = trigger.parts(construction).ok_or(fault)?;
            if !ids.contains_key(&parts) {
                let [subject, predicate, object] = parts;
                let whole = [identity(subject)?, identity(predicate)?, identity(object)?];
                new.insert(quoted_identity(&whole), parts);
            }
        }
    }
    identities.reserve_exact(new.len());
    let mut quoted = Vec::with_capacity(new.len());
    for (id, (identity, parts)) in (next..).zip(new) {
        identities.push(identity);
        quoted.push((id, parts));
        ids.insert(parts, id);
    }
    for trigger in active {
        trigger.built.reserve_exact(trigger.law.built.len());
        for &construction in &trigger.law.built {
            let parts = trigger.parts(construction).ok_or(fault)?;
            trigger.built.push(*ids.get(&parts).ok_or(fault)?);
        }
    }
    Ok(quoted)
}

/// What one pass adds.
struct Room {
    /// The number of witnesses.
    new: usize,
    /// The number of head rows.
    given: usize,
    /// The bytes that the witnesses box.
    boxed: u64,
}

/// The identity of each witness of the active triggers, with the position of
/// its trigger and its variable.
fn create(
    active: &[Trigger<'_>],
    new: usize,
    instance: &Instance<'_>,
    meter: &mut dyn Meter,
) -> Result<Vec<(Digest, usize, u32)>, Halt> {
    let mut created = Vec::with_capacity(new);
    for (place, trigger) in active.iter().enumerate() {
        let frontier = trigger.frontier()?;
        let law = trigger.law;
        for (variable, _) in (0_u32..).zip(law.universals..law.width) {
            meter.reserve(2_u64.saturating_add(frontier.len() as u64))?;
            let digests = frontier.iter().map(|&id| instance.identity(id));
            let digests = listed(digests)?;
            let identity = witness_identity(&law.identity, variable, &digests);
            created.push((identity, place, variable));
        }
    }
    Ok(created)
}
