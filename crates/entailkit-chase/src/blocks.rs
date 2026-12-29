// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The search for a block: a derivation that a rule never fires with one
//! kind of witness as the value of one of its variables.
//!
//! The search gives each variable of the creating rule and of the rule that
//! would fire a value of its own. The rows that such a firing presumes are
//! the body and the head of the creating rule and the body of the other.
//! They are closed under the rules with no existential variable, by the
//! rounds of `entailkit-datalog`, and the head is looked up in the result.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{Digest, Quantity, bytes_of, gather_bytes, lists_bytes, map_bytes};
use entailkit_datalog::{Ground, Halt, Instance, Passes, Pattern};
use entailkit_evidence::{
    Block, BlockStep, Mismatch, Placeholder, Support, Value, witness_identity,
};
use entailkit_ir::{PreparedTheory, Rule, SignedAtom};
use entailkit_relations::{Slot, Solutions};

use crate::acyclicity::Desk;

/// The firings of a rule in which one variable holds a witness of one
/// existential variable.
#[derive(Clone, Copy)]
pub(crate) struct Firing<'a> {
    /// The rule that creates the witness, with its position.
    pub(crate) creator: (u32, &'a Rule),
    pub(crate) witness: u32,
    /// The rule that would fire, with its position.
    pub(crate) rule: (u32, &'a Rule),
    pub(crate) variable: u32,
}

const FAULT: Halt = Halt::Failed(Mismatch::Length);

/// Searches for a block of some firings.
pub(crate) fn search(
    theory: &PreparedTheory,
    firing: Firing<'_>,
    desk: &mut Desk<'_>,
) -> Result<Option<Block>, Halt> {
    let mut passes = Passes::default();
    let mark = desk.memory.held();
    let found = blocked(theory, firing, &mut passes, desk);
    desk.meter.release(Quantity::Facts, passes.facts());
    desk.meter.release(Quantity::Memory, passes.memory());
    if let Ok(block) = &found {
        let kept = block.as_ref().map_or(0, Block::memory);
        let kept = mark.saturating_add(kept);
        desk.memory.rewind(kept, desk.meter);
    }
    found
}

/// Searches for a block in some passes that hold nothing.
fn blocked(
    theory: &PreparedTheory,
    firing: Firing<'_>,
    passes: &mut Passes,
    desk: &mut Desk<'_>,
) -> Result<Option<Block>, Halt> {
    let (position, rule) = firing.rule;
    let mut instance = Instance::open(theory, &[], passes, desk.meter)?;
    // The rules with an empty body hold in the first pass alone.
    instance.close(desk.meter)?;
    let presumed = Presumed::add(&mut instance, firing, desk)?;
    instance.close(desk.meter)?;
    let width = rule.variables.len();
    let mut solutions = Solutions::start(width, desk.meter)?;
    for atom in &rule.head {
        let atom = instance.pattern(atom, width, desk.meter)?;
        let bound = bytes_of::<Slot<u32>>(atom.slots().len());
        desk.memory.hold(bound, desk.meter)?;
        let atom = atom.bound(|variable| presumed.values.get(&variable).copied());
        let next = instance.extend(&solutions, &atom, desk.meter)?;
        desk.meter.release(Quantity::Memory, solutions.memory());
        solutions = next;
        if solutions.is_empty() {
            desk.meter.release(Quantity::Memory, solutions.memory());
            instance.end(desk.meter);
            return Ok(None);
        }
    }
    let mut probe = solutions.probe(desk.meter)?;
    let created = width.saturating_sub(presumed.values.len());
    let named = bytes_of::<u32>(created);
    let read = bytes_of::<(usize, Support)>(rule.head.len());
    desk.memory.hold(named.saturating_add(read), desk.meter)?;
    let mut values = Vec::with_capacity(created);
    for variable in (rule.universals()..).take(created) {
        let value = probe.value(variable, 0, desk.meter)?;
        // Any value does for a variable that no head atom holds.
        values.push(value.unwrap_or(presumed.first));
    }
    let mut facts = Vec::with_capacity(rule.head.len());
    for atom in 0..rule.head.len() {
        let fact = probe.fact(atom, 0, desk.meter)?;
        facts.push(
            fact.and_then(|fact| usize::try_from(fact).ok())
                .ok_or(FAULT)?,
        );
    }
    let bytes = solutions.memory();
    drop(probe);
    drop(solutions);
    desk.meter.release(Quantity::Memory, bytes);
    let (steps, places) = presumed.steps(&instance, &facts, desk)?;
    let place = |fact| places.get(fact).copied().ok_or(FAULT);
    let head = entailkit_core::listed(facts.iter().map(place))?;
    // The list of steps moves to a space of its own number.
    let listed = bytes_of::<BlockStep>(steps.len());
    desk.memory.hold(listed, desk.meter)?;
    let block = Block {
        rule: position,
        variable: firing.variable,
        creator: firing.creator.0,
        witness: firing.witness,
        steps: steps.into(),
        values: presumed.placeholders(&instance, &values, desk)?.into(),
        head: head.into(),
    };
    instance.end(desk.meter);
    Ok(Some(block))
}

/// The rows that a firing presumes, as an instance holds them.
struct Presumed {
    /// The id of the first variable of the creating rule.
    first: u32,
    /// The id of the value of each universal variable of the rule.
    values: BTreeMap<u32, u32>,
    /// What each issued id stands for, by its number among them.
    names: BTreeMap<u32, Placeholder>,
    /// The origin of each row, in the order the instance was given them.
    rows: Vec<Support>,
}

impl Presumed {
    fn add(
        instance: &mut Instance<'_>,
        firing: Firing<'_>,
        desk: &mut Desk<'_>,
    ) -> Result<Self, Halt> {
        let ((_, creator), (_, rule)) = (firing.creator, firing.rule);
        let number = creator.variables.len();
        let universals = usize::try_from(rule.universals()).unwrap_or(usize::MAX);
        let most = number.saturating_add(universals);
        let placed = lists_bytes::<Placeholder>(1, most);
        let numbered = gather_bytes::<(Placeholder, u32)>(most);
        let mapped = gather_bytes::<(u32, u32)>(most).saturating_mul(2);
        let back = gather_bytes::<(u32, Placeholder)>(most);
        for listed in [placed, bytes_of::<Digest>(most), numbered, mapped, back] {
            desk.memory.hold(listed, desk.meter)?;
        }
        let others = (0..rule.universals()).filter(|&variable| variable != firing.variable);
        let creators = (0..).zip(&creator.variables);
        let names = creators.map(|(variable, _)| Placeholder::Creator(variable));
        let names: Vec<_> = names.chain(others.map(Placeholder::Blocked)).collect();
        let identity = |name: &Placeholder| -> Digest {
            match *name {
                // The frontier tells the variables of one rule used twice apart.
                Placeholder::Blocked(variable) => {
                    witness_identity(&rule.identity, variable, &[rule.identity])
                }
                Placeholder::Creator(variable) => {
                    witness_identity(&creator.identity, variable, &[])
                }
                Placeholder::Constant(_) => creator.identity,
            }
        };
        let identities: Vec<_> = names.iter().map(identity).collect();
        let first = instance.next()?;
        let ids: BTreeMap<Placeholder, u32> = names.iter().copied().zip(first..).collect();
        let created = creator.universals().saturating_add(firing.witness);
        let value = |variable| {
            let name = if variable == firing.variable {
                Placeholder::Creator(created)
            } else {
                Placeholder::Blocked(variable)
            };
            let id = ids.get(&name).copied().ok_or(FAULT)?;
            Ok::<_, Halt>((variable, id))
        };
        let values: BTreeMap<u32, u32> = (0..rule.universals())
            .map(value)
            .collect::<Result<_, _>>()?;
        let created: BTreeMap<u32, u32> =
            (0..).zip(first..).take(creator.variables.len()).collect();

        let mut rows = Vec::new();
        let mut given: Vec<(Pattern, _)> = Vec::new();
        let mut presume = |atoms: &[SignedAtom],
                           width: usize,
                           values: &BTreeMap<u32, u32>,
                           origin: fn(u32) -> Support| {
            for (place, atom) in (0..).zip(atoms) {
                let pattern = instance.pattern(atom, width, desk.meter)?;
                // The bound atom, its row and the copy of the row.
                let bound = bytes_of::<(Slot<u32>, u32, u32)>(pattern.slots().len());
                desk.memory.hold(bound, desk.meter)?;
                desk.memory.grow(&mut rows, 1, desk.meter)?;
                desk.memory.grow(&mut given, 1, desk.meter)?;
                let row = pattern
                    .bound(|variable| values.get(&variable).copied())
                    .row();
                given.push((pattern, row.ok_or(FAULT)?));
                rows.push(origin(place));
            }
            Ok::<_, Halt>(())
        };
        let width = creator.variables.len();
        presume(&creator.body, width, &created, Support::CreatorBody)?;
        presume(&creator.head, width, &created, Support::CreatorHead)?;
        presume(&rule.body, rule.variables.len(), &values, Support::Body)?;
        let listed = bytes_of::<(&Pattern, Box<[u32]>)>(given.len());
        desk.memory.hold(listed, desk.meter)?;
        let given = given.iter().map(|(pattern, row)| (pattern, row.clone()));
        let given: Vec<_> = given.collect();
        instance.add(&identities, &given, desk.meter)?;
        Ok(Self {
            first,
            values,
            names: (0..).zip(names).collect(),
            rows,
        })
    }

    fn placeholders(
        &self,
        instance: &Instance<'_>,
        ids: &[u32],
        desk: &mut Desk<'_>,
    ) -> Result<Vec<Placeholder>, Halt> {
        let placeholder = |&id: &u32| match instance.value(id)? {
            Value::Constant(term) => Ok(Placeholder::Constant(term)),
            Value::Witness(issued) => self.names.get(&issued).copied().ok_or(FAULT),
            // The instance of a block is given no triple term.
            #[cfg(feature = "construction-exercise")]
            Value::Quoted(_) => Err(FAULT),
        };
        let listed = bytes_of::<Placeholder>(ids.len());
        desk.memory.hold(listed, desk.meter)?;
        entailkit_core::listed(ids.iter().map(placeholder))
    }

    /// The steps that some facts rest on, in order, and what each fact they
    /// use is in a block.
    fn steps(
        &self,
        instance: &Instance<'_>,
        facts: &[usize],
        desk: &mut Desk<'_>,
    ) -> Result<(Vec<BlockStep>, BTreeMap<usize, Support>), Halt> {
        let grounds = instance.grounds(desk.meter)?;
        let listed = gather_bytes::<usize>(facts.len());
        desk.memory.hold(listed, desk.meter)?;
        let mut open: BTreeSet<usize> = facts.iter().copied().collect();
        let mut used = BTreeSet::new();
        // A fact rests on earlier facts, so each is taken once.
        while let Some(fact) = open.pop_last() {
            desk.meter.reserve(1)?;
            desk.memory.enter::<usize, _>(used.len(), desk.meter)?;
            used.insert(fact);
            if let Some(Ground::Rule { premises, .. }) = grounds.get(fact) {
                for &premise in *premises {
                    desk.memory.enter::<usize, _>(open.len(), desk.meter)?;
                    open.insert(premise);
                }
            }
        }
        let listed = map_bytes::<(usize, Support)>(used.len());
        desk.memory.hold(listed, desk.meter)?;
        let mut steps = Vec::new();
        let mut places = BTreeMap::new();
        for fact in used {
            let place = match *grounds.get(fact).ok_or(FAULT)? {
                Ground::Given(row) => *self.rows.get(row).ok_or(FAULT)?,
                Ground::Rule {
                    rule,
                    substitution,
                    premises,
                } => {
                    let entries = substitution.len().saturating_add(premises.len());
                    desk.meter.reserve(1_u64.saturating_add(entries as u64))?;
                    let listed = bytes_of::<Support>(premises.len());
                    desk.memory.hold(listed, desk.meter)?;
                    desk.memory.grow(&mut steps, 1, desk.meter)?;
                    let place = |fact| places.get(fact).copied().ok_or(FAULT);
                    let rests = entailkit_core::listed(premises.iter().map(place))?;
                    let step = BlockStep {
                        rule,
                        substitution: self.placeholders(instance, substitution, desk)?.into(),
                        premises: rests.into(),
                    };
                    let place = u32::try_from(steps.len()).map_err(|_overflow| FAULT)?;
                    steps.push(step);
                    Support::Step(place)
                }
                // No scope is selected, so no claim is a fact.
                Ground::Claim(_) => return Err(FAULT),
            };
            places.insert(fact, place);
        }
        let listed = bytes_of::<Ground<'_>>(grounds.capacity());
        drop(grounds);
        desk.meter.release(Quantity::Memory, listed);
        Ok((steps, places))
    }
}
