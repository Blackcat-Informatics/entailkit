// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The replay of the blocks of a termination certificate.
//!
//! A block covers every firing of an existential rule in which one variable
//! has a witness of one existential variable as its value. The check reads
//! the rows that such a firing presumes from the two rules, with their
//! variables as values. It replays the steps on them and looks up the row
//! of each head atom. A row derived from variables is derived from every
//! choice of their values, so the head holds before the rule is tested.
//!
//! A stated value needs no check of its own. Every variable of a rule with
//! no existential variable is in the body, and every existential variable is
//! in the head, so the value stands in a row that the check looks up.

use alloc::boxed::Box;
use alloc::collections::BTreeSet;
use alloc::vec::Vec;

use entailkit_core::{bytes_of, map_bytes};
use entailkit_evidence::{Block, BlockStep, Placeholder, Support, Uncertain};
use entailkit_ir::{Rule, SignedAtom};

use crate::chase::{Atom, Node, at};
use crate::{Reader, Refusal, count};

/// What a block covers: the creating rule, the ordinal of the witness, the
/// blocked rule and its variable.
pub(crate) type Key = (u32, u32, u32, u32);

/// A row over the variables of the two rules.
type Row = (Node, Box<[Placeholder]>);

/// Replays every block and returns what they cover.
pub(crate) fn replayed(
    reader: &mut Reader<'_>,
    blocks: &[Block],
) -> Result<BTreeSet<Key>, Refusal> {
    reader.hold(map_bytes::<Key>(blocks.len()))?;
    let mut covered = BTreeSet::new();
    for (entry, block) in blocks.iter().enumerate() {
        reader.meter.reserve(1)?;
        let entry = count(entry);
        let rules = reader.theory.rules();
        let rule = at(rules, block.rule);
        let rule = rule.filter(|rule| rule.existentials > 0 && block.variable < rule.universals());
        let creator = at(rules, block.creator);
        let creator = creator.filter(|creator| block.witness < creator.existentials);
        let key = (block.creator, block.witness, block.rule, block.variable);
        let (Some(rule), Some(creator), true) = (rule, creator, covered.insert(key)) else {
            return Err(Uncertain::Block { entry }.into());
        };
        let mark = reader.mark();
        Replay::open(reader, entry, block, rule, creator)?.check(reader, block, rule)?;
        reader.rewind(mark);
    }
    Ok(covered)
}

/// The rows of one block.
struct Replay {
    entry: u32,
    /// The value of each universal variable of the blocked rule.
    values: Vec<Placeholder>,
    creator_body: Vec<Row>,
    creator_head: Vec<Row>,
    body: Vec<Row>,
    steps: Vec<Row>,
}

impl Replay {
    /// Reads the rows that a firing with the witness presumes.
    fn open(
        reader: &mut Reader<'_>,
        entry: u32,
        block: &Block,
        rule: &Rule,
        creator: &Rule,
    ) -> Result<Self, Refusal> {
        let creators = count(creator.variables.len());
        // The values of the creator, those of the rule, and those with the
        // values of the existential variables.
        let values = rule.variables.len().saturating_mul(2);
        let values = values.saturating_add(creator.variables.len());
        let steps = bytes_of::<Row>(block.steps.len());
        reader.hold(steps.saturating_add(bytes_of::<Placeholder>(values)))?;
        let created: Vec<_> = (0..creators).map(Placeholder::Creator).collect();
        let witness = Placeholder::Creator(creator.universals().saturating_add(block.witness));
        let value = |variable| {
            if variable == block.variable {
                witness
            } else {
                Placeholder::Blocked(variable)
            }
        };
        let values: Vec<_> = (0..rule.universals()).map(value).collect();
        Ok(Self {
            entry,
            creator_body: rows(reader, creator, &creator.body, &created)?,
            creator_head: rows(reader, creator, &creator.head, &created)?,
            body: rows(reader, rule, &rule.body, &values)?,
            steps: Vec::with_capacity(block.steps.len()),
            values,
        })
    }

    /// Checks the steps and the head of the blocked rule.
    fn check(mut self, reader: &mut Reader<'_>, block: &Block, rule: &Rule) -> Result<(), Refusal> {
        for (step, stated) in block.steps.iter().enumerate() {
            let row = self.step(reader, stated)?;
            let (entry, step) = (self.entry, count(step));
            let row = row.ok_or(Uncertain::Replay { entry, step })?;
            self.steps.push(row);
        }
        let entry = self.entry;
        let created = block.values.len() == rule.variables.len().saturating_sub(self.values.len());
        if !created {
            return Err(Uncertain::Open { entry }.into());
        }
        let values = [&*self.values, &block.values].concat();
        let head = rows(reader, rule, &rule.head, &values)?;
        if !self.held(reader, &head, &block.head)? {
            return Err(Uncertain::Open { entry }.into());
        }
        Ok(())
    }

    /// What a step concludes, or `None` when it does not follow.
    fn step(&self, reader: &mut Reader<'_>, step: &BlockStep) -> Result<Option<Row>, Refusal> {
        reader
            .meter
            .reserve(1_u64.saturating_add(step.substitution.len() as u64))?;
        let law = at(reader.theory.rules(), step.rule);
        let Some(law) = law.filter(|law| reader.theory.definite_head(law).is_some()) else {
            return Ok(None);
        };
        let fits = step.substitution.len() == law.variables.len();
        if !fits {
            return Ok(None);
        }
        let mark = reader.mark();
        let body = rows(reader, law, &law.body, &step.substitution)?;
        if !self.held(reader, &body, &step.premises)? {
            return Ok(None);
        }
        drop(body);
        reader.rewind(mark);
        Ok(rows(reader, law, &law.head, &step.substitution)?.pop())
    }

    /// Whether each of some rows is the row that its support names.
    fn held(
        &self,
        reader: &mut Reader<'_>,
        rows: &[Row],
        supports: &[Support],
    ) -> Result<bool, Refusal> {
        reader.meter.reserve(supports.len() as u64)?;
        let named = |support: &Support| match *support {
            Support::CreatorBody(atom) => at(&self.creator_body, atom),
            Support::CreatorHead(atom) => at(&self.creator_head, atom),
            Support::Body(atom) => at(&self.body, atom),
            Support::Step(step) => at(&self.steps, step),
        };
        let mut pairs = rows.iter().zip(supports);
        Ok(rows.len() == supports.len() && pairs.all(|(row, support)| named(support) == Some(row)))
    }
}

/// The rows of some atoms of a rule when each variable has its value.
fn rows(
    reader: &mut Reader<'_>,
    rule: &Rule,
    atoms: &[SignedAtom],
    values: &[Placeholder],
) -> Result<Vec<Row>, Refusal> {
    let width = count(rule.variables.len());
    reader.hold(bytes_of::<Row>(atoms.len()))?;
    let mut rows = Vec::with_capacity(atoms.len());
    for atom in atoms {
        let read = Atom::read(reader, atom, width)?;
        let row = read.row(reader, Placeholder::Constant, values)?;
        rows.push((read.node, row));
    }
    Ok(rows)
}
