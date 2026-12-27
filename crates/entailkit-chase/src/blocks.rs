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

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;

use entailkit_core::{Digest, Quantity};
use entailkit_datalog::{Ground, Halt, Instance, Passes, Pattern};
use entailkit_evidence::{
    Block, BlockStep, Meter, Mismatch, Placeholder, Support, Value, witness_identity,
};
use entailkit_ir::{PreparedTheory, Rule, SignedAtom};
use entailkit_relations::Solutions;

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
    meter: &mut dyn Meter,
) -> Result<Option<Block>, Halt> {
    let mut passes = Passes::default();
    let found = blocked(theory, firing, &mut passes, meter);
    meter.release(Quantity::Facts, passes.facts());
    meter.release(Quantity::Memory, passes.memory());
    found
}

/// Searches for a block in some passes that hold nothing.
fn blocked(
    theory: &PreparedTheory,
    firing: Firing<'_>,
    passes: &mut Passes,
    meter: &mut dyn Meter,
) -> Result<Option<Block>, Halt> {
    let (position, rule) = firing.rule;
    let mut instance = Instance::open(theory, &[], passes, meter)?;
    // The rules with an empty body hold in the first pass alone.
    instance.close(meter)?;
    let presumed = Presumed::add(&mut instance, firing, meter)?;
    instance.close(meter)?;
    let width = rule.variables.len();
    let mut solutions = Solutions::start(width, meter)?;
    for atom in &rule.head {
        let atom = instance.pattern(atom, width, meter)?;
        let atom = atom.bound(|variable| presumed.values.get(&variable).copied());
        let next = instance.extend(&solutions, &atom, meter)?;
        meter.release(Quantity::Memory, solutions.memory());
        solutions = next;
        if solutions.is_empty() {
            meter.release(Quantity::Memory, solutions.memory());
            instance.end(meter);
            return Ok(None);
        }
    }
    let mut probe = solutions.probe();
    let mut values = Vec::new();
    for variable in (rule.universals()..).take(width.saturating_sub(presumed.values.len())) {
        let value = probe.value(variable, 0, meter)?;
        // Any value does for a variable that no head atom holds.
        values.push(value.unwrap_or(presumed.first));
    }
    let mut facts = Vec::with_capacity(rule.head.len());
    for atom in 0..rule.head.len() {
        let fact = probe.fact(atom, 0, meter)?;
        facts.push(
            fact.and_then(|fact| usize::try_from(fact).ok())
                .ok_or(FAULT)?,
        );
    }
    meter.release(Quantity::Memory, solutions.memory());
    let (steps, places) = presumed.steps(&instance, &facts, meter)?;
    let head = facts.iter().map(|fact| places.get(fact).copied());
    let block = Block {
        rule: position,
        variable: firing.variable,
        creator: firing.creator.0,
        witness: firing.witness,
        steps: steps.into(),
        values: presumed.placeholders(&instance, &values)?.into(),
        head: head.collect::<Option<_>>().ok_or(FAULT)?,
    };
    instance.end(meter);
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
        meter: &mut dyn Meter,
    ) -> Result<Self, Halt> {
        let ((_, creator), (_, rule)) = (firing.creator, firing.rule);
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
                let pattern = instance.pattern(atom, width, meter)?;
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
        let given: Vec<_> = given
            .iter()
            .map(|(pattern, row)| (pattern, row.clone()))
            .collect();
        instance.add(&identities, &given, meter)?;
        Ok(Self {
            first,
            values,
            names: (0..).zip(names).collect(),
            rows,
        })
    }

    fn placeholders(&self, instance: &Instance<'_>, ids: &[u32]) -> Result<Vec<Placeholder>, Halt> {
        let placeholder = |&id: &u32| match instance.value(id)? {
            Value::Constant(term) => Ok(Placeholder::Constant(term)),
            Value::Witness(issued) => self.names.get(&issued).copied().ok_or(FAULT),
        };
        ids.iter().map(placeholder).collect()
    }

    /// The steps that some facts rest on, in order, and what each fact they
    /// use is in a block.
    fn steps(
        &self,
        instance: &Instance<'_>,
        facts: &[usize],
        meter: &mut dyn Meter,
    ) -> Result<(Vec<BlockStep>, BTreeMap<usize, Support>), Halt> {
        let grounds = instance.grounds(meter)?;
        let mut open: BTreeSet<usize> = facts.iter().copied().collect();
        let mut used = BTreeSet::new();
        // A fact rests on earlier facts, so each is taken once.
        while let Some(fact) = open.pop_last() {
            meter.reserve(1)?;
            used.insert(fact);
            if let Some(Ground::Rule { premises, .. }) = grounds.get(fact) {
                open.extend(premises.iter());
            }
        }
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
                    meter.reserve(1_u64.saturating_add(entries as u64))?;
                    let premises = premises.iter().map(|fact| places.get(fact).copied());
                    let step = BlockStep {
                        rule,
                        substitution: self.placeholders(instance, substitution)?.into(),
                        premises: premises.collect::<Option<_>>().ok_or(FAULT)?,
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
        Ok((steps, places))
    }
}
