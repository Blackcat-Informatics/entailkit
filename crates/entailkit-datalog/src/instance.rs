// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The rows of a whole theory that a chase closes and adds to.
//!
//! An instance is evaluated by the rounds of [`evaluate`](crate::evaluate),
//! with every signed relation in one stratum. A pass that begins with rows
//! given from outside then continues from those rows: they are the newest
//! run of each relation, and the first commit of the pass reads the rows
//! before them as settled.
//!
//! The rows hold ids. The constants have the first ids in the order of
//! their digests, and each witness has an id after every id before it. A
//! row of an instance can therefore hold an id that names no constant.

use alloc::boxed::Box;
use alloc::collections::btree_map::Entry as Slotted;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::Digest;
use entailkit_evidence::{ChaseRow, ChaseTable, Meter, Mismatch, Value};
use entailkit_ir::{PreparedTheory, ScopeId, SignedAtom};
use entailkit_relations::{Records, Run, Slot, Solutions, merged};

use crate::Halt;
use crate::commit::identity;
use crate::program::{Node, Program, Reader};
use crate::propose::{Witnesses, witness};
use crate::rounds::{Lowered, advance, lower, lowered, seed};
use crate::state::{Entry, Materialization, Origin, SETTLED};

/// An atom of a rule, read for an [`Instance`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    /// The number of the signed relation.
    node: usize,
    slots: Vec<Slot<u32>>,
}

impl Pattern {
    /// What stands at each operand: the id of a constant or a variable.
    #[must_use]
    pub fn slots(&self) -> &[Slot<u32>] {
        &self.slots
    }

    /// The atom with an id for each variable that `value` gives one.
    #[must_use]
    pub fn bound(&self, value: impl Fn(u32) -> Option<u32>) -> Self {
        let bind = |slot: &Slot<u32>| match *slot {
            Slot::Variable(variable) => value(variable).map_or(*slot, Slot::Constant),
            Slot::Constant(_) => *slot,
        };
        Self {
            node: self.node,
            slots: self.slots.iter().map(bind).collect(),
        }
    }

    /// The row of an atom that has no variable.
    #[must_use]
    pub fn row(&self) -> Option<Box<[u32]>> {
        let id = |slot: &Slot<u32>| match *slot {
            Slot::Constant(id) => Some(id),
            Slot::Variable(_) => None,
        };
        self.slots.iter().map(id).collect()
    }
}

/// How a row of an [`Instance`] came to hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground<'a> {
    /// The claim at this position of the theory states it.
    Claim(u32),
    /// A rule with no existential variable concludes it.
    Rule {
        /// The position of the rule.
        rule: u32,
        /// The id of the value of each variable.
        substitution: &'a [u32],
        /// The number of the fact each body literal reads.
        premises: &'a [usize],
    },
    /// The caller gave it, as the row of this number among all it gave.
    Given(usize),
}

/// The rows before a pass and the rows it added, of one relation.
type Split = (Run, Run);

/// The rows of every signed relation of a theory, closed under its rules
/// with no existential variable.
///
/// The value opens with the claims of the selected scopes.
/// [`Instance::close`] ends pass zero, and each [`Instance::add`] opens the
/// next pass with rows that rest on no rule here. The facts are numbered in
/// the order they were added, from zero.
///
/// Every operation reserves its steps before it takes them. An operation
/// that fails can leave the value part way through a pass, so a caller does
/// not use it again.
pub struct Instance<'a> {
    theory: &'a PreparedTheory,
    program: Program<'a>,
    /// The number of each signed relation.
    index: BTreeMap<Node, usize>,
    selected: BTreeSet<ScopeId>,
    plans: Vec<Lowered>,
    state: Materialization,
    /// The number of facts before each pass.
    starts: Vec<usize>,
    /// The number of rows given so far.
    given: usize,
    /// The relations read in two parts since the last pass closed.
    split: BTreeMap<usize, Split>,
}

impl core::fmt::Debug for Instance<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut fields = formatter.debug_struct("Instance");
        fields.field("passes", &self.starts.len());
        fields.field("facts", &self.state.facts.len());
        fields.finish_non_exhaustive()
    }
}

impl<'a> Instance<'a> {
    /// Reads every rule and every claim of a theory and opens pass zero with
    /// the asserted claims of the selected scopes.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation and
    /// [`Halt::Unsupported`] for a rule or a selected claim with an argument
    /// that is neither a constant nor a rule variable, and for a rule with
    /// no existential variable whose body does not bind one of its
    /// variables.
    pub fn open(
        theory: &'a PreparedTheory,
        premises: &[ScopeId],
        meter: &mut dyn Meter,
    ) -> Result<Self, Halt> {
        meter.reserve(premises.len() as u64)?;
        let selected: BTreeSet<ScopeId> = premises.iter().copied().collect();
        let mut reader = Reader { theory, meter };
        let (program, named) = reader.whole()?;
        let dictionary = reader.constants(&program, named)?;
        let mut state = Materialization::default();
        state.begin(&program.nodes, &selected, dictionary);
        let mut plans = Vec::new();
        for stratum in &program.strata {
            plans.extend(lower(&stratum.plans, &state.dictionary, &mut reader)?);
            seed(&program, stratum, &mut state, &mut reader, &selected)?;
        }
        reader.meter.reserve(program.nodes.len() as u64)?;
        let index = program.nodes.iter().copied().zip(0..).collect();
        Ok(Self {
            theory,
            program,
            index,
            selected,
            plans,
            state,
            starts: vec![0],
            given: 0,
            split: BTreeMap::new(),
        })
    }

    /// Reads an atom of a rule with a number of variables.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation,
    /// [`Halt::Unsupported`] for an argument that is neither a constant nor
    /// a variable of the rule, and [`Halt::Failed`] for an atom of another
    /// theory.
    pub fn pattern(
        &self,
        atom: &SignedAtom,
        variables: usize,
        meter: &mut dyn Meter,
    ) -> Result<Pattern, Halt> {
        let fault = Halt::Failed(Mismatch::Foreign);
        let mut reader = self.reader(meter);
        let slots = reader.operands(atom, &mut vec![false; variables])?;
        let node = self.index.get(&(atom.sign, atom.relation)).copied();
        Ok(Pattern {
            node: node.ok_or(fault)?,
            slots: lowered(&slots, &self.state.dictionary, &mut reader)?,
        })
    }

    const fn reader<'m>(&self, meter: &'m mut dyn Meter) -> Reader<'a, 'm> {
        Reader {
            theory: self.theory,
            meter,
        }
    }

    /// Adds every row that follows from the rows by the rules with no
    /// existential variable. The pass is then closed.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation.
    pub fn close(&mut self, meter: &mut dyn Meter) -> Result<(), Halt> {
        let theory = self.theory;
        let mut reader = Reader { theory, meter };
        while let Some(stratum) = self.program.strata.get(self.state.stratum) {
            advance(stratum, &self.plans, &mut self.state, &mut reader)?;
        }
        Ok(())
    }

    /// The ways a body holds in the closed rows that read a row added in
    /// the last pass, each way once: one batch for each literal, of the ways
    /// in which it is the last to read such a row. A body with no literal
    /// holds once, in pass zero.
    ///
    /// The ways follow the content of the rows. A relation is parted once in
    /// a pass into the rows before it and the rows it added, and that spends
    /// two passes over the relation.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation.
    pub fn matches(
        &mut self,
        body: &[Pattern],
        variables: usize,
        meter: &mut dyn Meter,
    ) -> Result<Vec<Solutions>, Halt> {
        for pattern in body {
            self.part(pattern.node, meter)?;
        }
        if body.is_empty() {
            let opening = self.starts.len() == 1;
            let once = opening.then(|| Solutions::start(variables));
            return Ok(once.into_iter().collect());
        }
        let mut batches = Vec::with_capacity(body.len());
        for newest in 0..body.len() {
            meter.reserve(1_u64.saturating_add(variables as u64))?;
            let mut solutions = Solutions::start(variables);
            for (place, pattern) in body.iter().enumerate() {
                if solutions.is_empty() {
                    break;
                }
                let Some((before, added)) = self.split.get(&pattern.node) else {
                    return Err(Halt::Failed(Mismatch::Length));
                };
                let runs: &[&Run] = match place.cmp(&newest) {
                    core::cmp::Ordering::Less => &[before, added],
                    core::cmp::Ordering::Equal => &[added],
                    core::cmp::Ordering::Greater => &[before],
                };
                meter.reserve(1)?;
                solutions = solutions.extend(&pattern.slots, runs, &mut spend(meter))?;
            }
            if !solutions.is_empty() {
                batches.push(solutions);
            }
        }
        Ok(batches)
    }

    /// Parts a relation into the rows before the last pass and the rows it
    /// added.
    fn part(&mut self, node: usize, meter: &mut dyn Meter) -> Result<(), Halt> {
        if let Slotted::Vacant(slot) = self.split.entry(node) {
            let fault = Halt::Failed(Mismatch::Length);
            let extent = self.state.extents.get(node).ok_or(fault)?;
            let runs: Vec<&Run> = extent.rows.runs().collect();
            let start = self.starts.last().map_or(0, |&start| start as u64);
            let before = merged(&runs, &mut |fact| fact < start, &mut spend(meter))?;
            let added = merged(&runs, &mut |fact| fact >= start, &mut spend(meter))?;
            slot.insert((before, added));
        }
        Ok(())
    }

    /// Extends some solutions by every row that an atom reads.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation.
    pub fn extend(
        &self,
        solutions: &Solutions,
        pattern: &Pattern,
        meter: &mut dyn Meter,
    ) -> Result<Solutions, Halt> {
        meter.reserve(1)?;
        let extent = self.state.extents.get(pattern.node);
        let extent = extent.ok_or(Halt::Failed(Mismatch::Length))?;
        let runs: Vec<&Run> = extent.rows.runs().collect();
        solutions.extend(&pattern.slots, &runs, &mut spend(meter))
    }

    /// The content identity of the value with an id: the digest of a
    /// constant, or the identity its witness was given.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Failed`] for an id the instance did not issue.
    pub fn identity(&self, id: u32) -> Result<Digest, Halt> {
        identity(self.theory, &self.state.dictionary, id)
    }

    /// The value with an id. A witness is named by the number of witnesses
    /// issued before it.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Failed`] for an id the instance did not issue.
    pub fn value(&self, id: u32) -> Result<Value, Halt> {
        let dictionary = &self.state.dictionary;
        let witness = dictionary.witness(id).map(Value::Witness);
        let constant = dictionary.constant(id).map(Value::Constant);
        constant.or(witness).ok_or(Halt::Failed(Mismatch::Foreign))
    }

    /// Issues an id for each of some new witnesses, in the order given, and
    /// returns the first.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation and
    /// [`Halt::Failed`] when the ids do not suffice.
    pub fn issue(&mut self, witnesses: &[Digest], meter: &mut dyn Meter) -> Result<u32, Halt> {
        meter.reserve(witnesses.len() as u64)?;
        let dictionary = &mut self.state.dictionary;
        let first = dictionary.constants.len() + dictionary.witnesses.len();
        let end = first.saturating_add(witnesses.len());
        // The greatest id stands for no value.
        let first = u32::try_from(first).ok();
        let first = first.filter(|_| u32::try_from(end).is_ok());
        dictionary.witnesses.extend_from_slice(witnesses);
        first.ok_or(Halt::Failed(Mismatch::Length))
    }

    /// Opens the next pass with some rows, each of the relation of an atom.
    /// A row that holds already, or that an earlier one of them gives, adds
    /// no fact.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation and
    /// [`Halt::Failed`] for a row that does not fit its relation.
    pub fn add(
        &mut self,
        rows: &[(&Pattern, Box<[u32]>)],
        meter: &mut dyn Meter,
    ) -> Result<(), Halt> {
        let fault = Halt::Failed(Mismatch::Length);
        let mut listed: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (number, (pattern, _)) in rows.iter().enumerate() {
            listed.entry(pattern.node).or_default().push(number);
        }
        meter.reserve(rows.len() as u64)?;
        self.starts.push(self.state.facts.len());
        self.split.clear();
        for node in 0..self.program.nodes.len() {
            let numbers = listed.remove(&node).unwrap_or_default();
            let run = self.enter(node, rows, &numbers, meter)?;
            let extent = self.state.extents.get_mut(node).ok_or(fault)?;
            // Every relation takes a run, so that no newest run holds rows
            // of the pass before.
            let push = extent.rows.push(run, &mut spend(meter))?;
            extent.rows.install(push);
        }
        self.given = self.given.saturating_add(rows.len());
        self.state.stratum = 0;
        // Past the seed, a rule that reads no row is not applied again.
        self.state.commit = SETTLED + 1;
        Ok(())
    }

    /// Records the given rows of one relation that do not hold yet, and
    /// returns their run.
    fn enter(
        &mut self,
        node: usize,
        rows: &[(&Pattern, Box<[u32]>)],
        numbers: &[usize],
        meter: &mut dyn Meter,
    ) -> Result<Run, Halt> {
        let fault = Halt::Failed(Mismatch::Length);
        let row = |&number: &usize| rows.get(number).map(|(_, row)| &**row);
        let Some(arity) = numbers.first().and_then(row).map(<[u32]>::len) else {
            return Ok(Run::default());
        };
        let mut records = Records::new(arity);
        for number in numbers {
            let row = row(number).filter(|row| row.len() == arity).ok_or(fault)?;
            records.push(row, &mut spend(meter))?;
        }
        let extent = self.state.extents.get(node).ok_or(fault)?;
        let held: Vec<&Run> = extent.rows.runs().collect();
        let first = self.state.facts.len() as u64;
        let sorted = records.sort(&mut spend(meter))?;
        let mut spending = spend(meter);
        let mut least = |group: &[u64], _: &mut _| group.first().copied().ok_or(fault);
        let (run, kept) = sorted.run(&held, first, &mut least, &mut spending)?;
        drop(spending);
        for number in kept {
            let place = usize::try_from(number).ok();
            let number = place.and_then(|at| numbers.get(at)).ok_or(fault)?;
            let row = row(number).ok_or(fault)?;
            meter.reserve(2_u64.saturating_add(row.len() as u64))?;
            let key = row.iter().map(|&id| self.identity(id));
            let key = key.collect::<Result<_, Halt>>()?;
            let given = self.given.saturating_add(*number);
            self.state.facts.push(Some(Entry {
                node,
                key,
                origin: Origin::Given(given),
            }));
        }
        Ok(run)
    }

    /// How each fact came to hold, in the order of their numbers. A fact
    /// rests only on facts before it.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation.
    pub fn grounds(&self, meter: &mut dyn Meter) -> Result<Vec<Ground<'_>>, Halt> {
        let mut reader = self.reader(meter);
        reader.meter.reserve(self.state.facts.len() as u64)?;
        let mut stating = Witnesses::new();
        let mut grounds = Vec::with_capacity(self.state.facts.len());
        for entry in self.state.facts.iter().flatten() {
            grounds.push(match &entry.origin {
                Origin::Stated => Ground::Claim(witness(
                    &self.program,
                    &mut reader,
                    &self.selected,
                    &mut stating,
                    entry,
                )?),
                Origin::Rule {
                    rule,
                    substitution,
                    premises,
                } => Ground::Rule {
                    rule: *rule,
                    substitution,
                    premises,
                },
                Origin::Given(number) => Ground::Given(*number),
            });
        }
        Ok(grounds)
    }

    /// The rows of every signed relation that has one, each with the pass
    /// that added it. The relations are in the order of their content.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation.
    pub fn tables(&self, meter: &mut dyn Meter) -> Result<Box<[ChaseTable]>, Halt> {
        let mut tables = Vec::new();
        let mut account = spend(meter);
        for (&(sign, relation), extent) in self.program.nodes.iter().zip(&self.state.extents) {
            account(1)?;
            let mut rows = Vec::new();
            let mut read = |row: &[u32], fact: u64, account: &mut _| -> Result<(), Halt> {
                step(account, 1_u64.saturating_add(row.len() as u64))?;
                let values = row.iter().map(|&id| self.value(id));
                let begun = self.starts.partition_point(|&start| start as u64 <= fact);
                rows.push(ChaseRow {
                    values: values.collect::<Result<_, Halt>>()?,
                    pass: u32::try_from(begun.saturating_sub(1)).unwrap_or(u32::MAX),
                });
                Ok(())
            };
            for run in extent.rows.runs() {
                run.each(&mut read, &mut account)?;
            }
            if !rows.is_empty() {
                tables.push(ChaseTable {
                    sign,
                    relation,
                    rows: rows.into(),
                });
            }
        }
        Ok(tables.into())
    }
}

/// Spends steps on the account of an operator.
fn step(account: &mut impl FnMut(u64) -> Result<(), Halt>, steps: u64) -> Result<(), Halt> {
    account(steps)
}

/// A meter as the account that an operator of the relation store spends
/// from. The account returns [`Halt::Stopped`] for a refused reservation.
pub fn spend(meter: &mut dyn Meter) -> impl FnMut(u64) -> Result<(), Halt> {
    move |steps| meter.reserve(steps).map_err(Halt::from)
}
