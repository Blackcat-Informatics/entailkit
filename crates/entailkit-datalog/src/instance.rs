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
use core::mem;

use entailkit_core::{Digest, Quantity, Scratch, bytes_of, gather_bytes, grow, listed, map_bytes};
use entailkit_evidence::{ChaseRow, ChaseTable, Meter, Mismatch, Value, proof_size};
use entailkit_ir::{PreparedTheory, ScopeId, SignedAtom};
use entailkit_relations::{Records, Run, Slot, Solutions, merged};

use entailkit_terms::TermId;

use crate::Halt;
use crate::commit::{earliest, identity, room, runs};
use crate::program::{Node, Program, Reader, named_terms};
use crate::propose::{Witnesses, forget, witness};
use crate::rounds::{Lowered, extended, lower, lowered, run};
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
            Slot::Constant(id) => Ok(id),
            Slot::Variable(_) => Err(()),
        };
        let row = listed(self.slots.iter().map(id));
        row.ok().map(Vec::into_boxed_slice)
    }
}

/// The subject, the predicate and the object of a triple term that the head
/// of a rule builds: the id of a constant or a variable of the rule each.
pub type Construction = [Slot<u32>; 3];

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

/// A size that does not fit.
const FAULT: Halt = Halt::Failed(Mismatch::Length);

/// The rows before a pass and the rows it added, of one relation.
type Split = (Run, Run);

/// The rows that open a pass, each of the relation of an atom.
type Given<'r> = [(&'r Pattern, Box<[u32]>)];

/// What an [`Instance`] keeps of its passes.
///
/// A value starts empty and is filled by the instance opened on it. It is
/// bound to the prepared theory and the selected scopes of that instance.
/// Once an instance has opened, it changes only in whole steps whose work is
/// reserved first: the entry of the claims of one stratum, a commit of a
/// pass, and the rows that open the next pass with their witnesses. After a
/// refused reservation it is as the last whole step left it, and an instance
/// opened on it later continues from there.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Passes {
    state: Materialization,
    /// The number of facts before each pass, or nothing before the first.
    starts: Vec<usize>,
    /// The number of rows given so far.
    given: usize,
}

impl Passes {
    /// The facts of every pass through the last whole step.
    #[must_use]
    pub fn record(&self) -> crate::FactRecord<'_> {
        self.state.record_of_facts()
    }

    /// The facts of every pass so far.
    #[must_use]
    pub fn facts(&self) -> u64 {
        self.state.facts()
    }

    /// The bytes the passes request besides themselves. An instance holds
    /// this memory for as long as it holds the passes.
    #[must_use]
    pub fn memory(&self) -> u64 {
        let starts = bytes_of::<usize>(self.starts.capacity());
        starts.saturating_add(self.state.memory())
    }
}

/// The rows of every signed relation of a theory, closed under its rules
/// with no existential variable.
///
/// The value opens at the start of pass zero, or from the [`Passes`] an
/// earlier one left. [`Instance::close`] ends the pass. In pass zero it
/// first enters the asserted claims of the selected scopes. After it, each
/// [`Instance::add`] opens the next pass with rows that rest on no rule
/// here. The facts are numbered in the order they were added, from zero.
///
/// Every operation reserves its steps before it takes them.
pub struct Instance<'a> {
    theory: &'a PreparedTheory,
    program: Program<'a>,
    /// The number of each signed relation.
    index: BTreeMap<Node, usize>,
    selected: BTreeSet<ScopeId>,
    plans: Vec<Vec<Lowered>>,
    passes: &'a mut Passes,
    /// The relations read in two parts since the last pass closed.
    split: BTreeMap<usize, Split>,
    /// The memory of all of this but the passes and the rows in two parts.
    memory: Scratch,
}

impl core::fmt::Debug for Instance<'_> {
    fn fmt(&self, formatter: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let mut fields = formatter.debug_struct("Instance");
        fields.field("passes", &self.passes.starts.len());
        fields.field("facts", &self.passes.state.facts.len());
        fields.finish_non_exhaustive()
    }
}

impl<'a> Instance<'a> {
    /// Reads every rule and every claim of a theory and continues from the
    /// passes, or opens pass zero when they are empty. Pass zero opens with
    /// no row. The asserted claims of the selected scopes enter at the first
    /// [`Instance::close`].
    ///
    /// Every call reads the rules and lists the claims, whatever the passes
    /// hold.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation and
    /// [`Halt::Unsupported`] for a rule or a selected claim with an argument
    /// that is neither a constant nor a rule variable, and for a rule with
    /// no existential variable whose body does not bind one of its
    /// variables. Returns [`Halt::Failed`] for passes of other relations or
    /// other scopes.
    pub fn open(
        theory: &'a PreparedTheory,
        premises: &[ScopeId],
        passes: &'a mut Passes,
        meter: &mut dyn Meter,
    ) -> Result<Self, Halt> {
        meter.reserve(premises.len() as u64)?;
        let mut reader = Reader::new(theory, meter);
        let chosen = gather_bytes::<ScopeId>(premises.len());
        reader.memory.hold(chosen, reader.meter)?;
        let selected: BTreeSet<ScopeId> = premises.iter().copied().collect();
        let (program, named) = reader.whole()?;
        let listed = bytes_of::<TermId>(named.capacity());
        let mark = reader.memory.held().saturating_sub(listed);
        let state = &mut passes.state;
        if passes.starts.is_empty() {
            let dictionary = reader.constants(&program, named)?;
            state.begin(&program.nodes, &selected, dictionary, reader.meter)?;
            grow(&mut passes.starts, 1, reader.meter)?;
            passes.starts.push(0);
        } else {
            drop(named);
            if state.nodes != program.nodes || !state.selection.iter().eq(&selected) {
                return Err(Halt::Failed(Mismatch::Foreign));
            }
            reader.memory.rewind(mark, reader.meter);
        }
        let number = program.nodes.len();
        let listed = bytes_of::<Vec<Lowered>>(program.strata.len());
        let listed = listed.saturating_add(gather_bytes::<(Node, usize)>(number));
        let listed = listed.saturating_add(map_bytes::<(usize, Split)>(number));
        reader.memory.hold(listed, reader.meter)?;
        let mut plans = Vec::with_capacity(program.strata.len());
        for stratum in &program.strata {
            plans.push(lower(&stratum.plans, &state.dictionary, &mut reader)?);
        }
        reader.meter.reserve(program.nodes.len() as u64)?;
        let index = program.nodes.iter().copied().zip(0..).collect();
        Ok(Self {
            theory,
            program,
            index,
            selected,
            plans,
            passes,
            split: BTreeMap::new(),
            memory: reader.memory,
        })
    }

    /// Reads an atom of a rule with a number of variables. The memory of the
    /// pattern is held until the instance ends.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation,
    /// [`Halt::Unsupported`] for an argument that is neither a constant nor
    /// a variable of the rule, and [`Halt::Failed`] for an atom of another
    /// theory.
    pub fn pattern(
        &mut self,
        atom: &SignedAtom,
        variables: usize,
        meter: &mut dyn Meter,
    ) -> Result<Pattern, Halt> {
        let fault = Halt::Failed(Mismatch::Foreign);
        meter.reserve(variables as u64)?;
        let mut reader = Reader::new(self.theory, meter);
        reader.memory = mem::take(&mut self.memory);
        let mark = reader.memory.held();
        let pattern = (|| {
            reader
                .memory
                .hold(bytes_of::<bool>(variables), reader.meter)?;
            let slots = reader.operands(atom, &mut vec![false; variables])?;
            let node = self.index.get(&(atom.sign, atom.relation)).copied();
            Ok(Pattern {
                node: node.ok_or(fault)?,
                slots: lowered(&slots, &self.passes.state.dictionary, &mut reader)?,
            })
        })();
        let kept = pattern
            .as_ref()
            .map_or(0, |p| bytes_of::<Slot<u32>>(p.slots.capacity()));
        reader
            .memory
            .rewind(mark.saturating_add(kept), reader.meter);
        self.memory = reader.memory;
        pattern
    }

    /// Reads the atom of the head of a rule with a number of variables, as
    /// [`Instance::pattern`] does, with the triple terms it builds. Each
    /// stands in the pattern as a variable: the first has the number after
    /// those of the rule and of the `before` triple terms that the earlier
    /// atoms of the head build, and the others follow it in order.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Instance::pattern`].
    pub fn head(
        &mut self,
        atom: &SignedAtom,
        variables: usize,
        before: usize,
        meter: &mut dyn Meter,
    ) -> Result<(Pattern, Vec<Construction>), Halt> {
        meter.reserve(variables as u64)?;
        let mut reader = Reader::new(self.theory, meter);
        reader.memory = mem::take(&mut self.memory);
        let mark = reader.memory.held();
        let read = self.built(atom, variables, before, &mut reader);
        let kept = read.as_ref().map_or(0, |(pattern, built)| {
            let slots = bytes_of::<Slot<u32>>(pattern.slots.capacity());
            slots.saturating_add(bytes_of::<Construction>(built.capacity()))
        });
        let kept = mark.saturating_add(kept);
        reader.memory.rewind(kept, reader.meter);
        self.memory = reader.memory;
        read
    }

    fn built(
        &self,
        atom: &SignedAtom,
        variables: usize,
        before: usize,
        reader: &mut Reader<'_, '_>,
    ) -> Result<(Pattern, Vec<Construction>), Halt> {
        let flags = bytes_of::<bool>(variables);
        reader.memory.hold(flags, reader.meter)?;
        let mut built = Vec::new();
        let slots = reader.head(atom, &mut vec![false; variables], before, &mut built)?;
        let dictionary = &self.passes.state.dictionary;
        let listed = bytes_of::<Construction>(built.len());
        reader.memory.hold(listed, reader.meter)?;
        let mut constructions = Vec::with_capacity(built.len());
        for parts in &built {
            let parts = lowered(parts, dictionary, reader)?;
            constructions.push(Construction::try_from(parts).map_err(|_parts| FAULT)?);
        }
        let node = self.index.get(&(atom.sign, atom.relation)).copied();
        let node = node.ok_or(Halt::Failed(Mismatch::Foreign))?;
        let slots = lowered(&slots, dictionary, reader)?;
        Ok((Pattern { node, slots }, constructions))
    }

    /// Adds every row that follows from the rows by the rules with no
    /// existential variable. The pass is then closed. In pass zero the
    /// asserted claims of the selected scopes enter first, stratum by
    /// stratum.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation.
    pub fn close(&mut self, meter: &mut dyn Meter) -> Result<(), Halt> {
        let theory = self.theory;
        let mut reader = Reader::new(theory, meter);
        let state = &mut self.passes.state;
        run(
            &self.program,
            &self.plans,
            state,
            &mut reader,
            &self.selected,
        )?;
        reader.end();
        Ok(())
    }

    /// The ways a body holds in the closed rows that read a row added in
    /// the last pass, each way once: one batch for each literal, of the ways
    /// in which it is the last to read such a row. A body with no literal
    /// holds once, in pass zero. The capacity of the list is held as memory,
    /// and each batch at [`Solutions::memory`].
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
            if self.passes.starts.len() != 1 {
                return Ok(Vec::new());
            }
            meter.reserve(1)?;
            meter.hold(Quantity::Memory, bytes_of::<Solutions>(1))?;
            return Ok(vec![Solutions::start(variables, meter)?]);
        }
        meter.hold(Quantity::Memory, bytes_of::<Solutions>(body.len()))?;
        let mut batches = Vec::with_capacity(body.len());
        for (newest, read) in body.iter().enumerate() {
            let added = self.split.get(&read.node).map(|(_, added)| added);
            if added.is_some_and(Run::is_empty) {
                meter.reserve(1)?;
                continue;
            }
            meter.reserve(1)?;
            let mut solutions = Solutions::start(variables, meter)?;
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
                solutions = extended(&solutions, &pattern.slots, runs, meter)?;
            }
            if solutions.is_empty() {
                meter.release(Quantity::Memory, solutions.memory());
            } else {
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
            let extent = self.passes.state.extents.get(node).ok_or(fault)?;
            let mut scratch = Scratch::default();
            let runs = runs(&extent.rows, &mut scratch, meter)?;
            let start = self.passes.starts.last().map_or(0, |&start| start as u64);
            let before = merged(&runs, &mut |fact| fact < start, meter)?;
            let added = merged(&runs, &mut |fact| fact >= start, meter)?;
            scratch.end(meter);
            slot.insert((before, added));
        }
        Ok(())
    }

    /// Gives back the memory of the relations that were read in two parts.
    fn join(&mut self, meter: &mut dyn Meter) {
        let split = self.split.values();
        let parted = split.fold(0, |sum, (before, added)| {
            sum + before.memory() + added.memory()
        });
        self.split.clear();
        meter.release(Quantity::Memory, parted);
    }

    /// Ends the use of the passes and gives back the memory of what the
    /// instance holds beside them.
    pub fn end(mut self, meter: &mut dyn Meter) {
        self.join(meter);
        self.memory.end(meter);
    }

    /// Extends some solutions by every row that an atom reads. The memory
    /// of those solutions stays held beside that of the result.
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
        let extent = self.passes.state.extents.get(pattern.node);
        let extent = extent.ok_or(Halt::Failed(Mismatch::Length))?;
        let mut scratch = Scratch::default();
        let runs = runs(&extent.rows, &mut scratch, meter)?;
        let found = solutions.extend(&pattern.slots, &runs, meter)?;
        scratch.end(meter);
        Ok(found)
    }

    /// The content identity of the value with an id: the digest of a
    /// constant, or the identity its witness was given.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Failed`] for an id the instance did not issue.
    pub fn identity(&self, id: u32) -> Result<Digest, Halt> {
        identity(self.theory, &self.passes.state.dictionary, id)
    }

    /// The value with an id. A witness is named by the number of witnesses
    /// issued before it.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Failed`] for an id the instance did not issue.
    pub fn value(&self, id: u32) -> Result<Value, Halt> {
        let dictionary = &self.passes.state.dictionary;
        let witness = dictionary.witness(id).map(Value::Witness);
        let constant = dictionary.constant(id).map(Value::Constant);
        let witness = witness.or(dictionary.built(id).map(Value::Quoted));
        constant.or(witness).ok_or(Halt::Failed(Mismatch::Foreign))
    }

    /// The triple terms that rules built, in the order of their ids: the id
    /// of each with those of its subject, its predicate and its object.
    #[must_use]
    pub fn quoted(&self) -> &[(u32, [u32; 3])] {
        &self.passes.state.dictionary.quoted
    }

    /// Every triple term with an id: those that constants name, and then
    /// those that rules built, as [`Instance::quoted`] gives them. No two have
    /// the same parts.
    pub fn structures(&self) -> impl Iterator<Item = (u32, [u32; 3])> {
        let dictionary = &self.passes.state.dictionary;
        let named = named_terms(self.theory).filter_map(|(name, parts)| {
            let [subject, predicate, object] = parts;
            let parts = [
                dictionary.id(subject)?,
                dictionary.id(predicate)?,
                dictionary.id(object)?,
            ];
            let id = dictionary.id(name)?;
            Some((id, parts))
        });
        named.chain(dictionary.quoted.iter().copied())
    }

    /// The number of the triple terms of [`Instance::structures`], at most.
    #[must_use]
    pub fn structured(&self) -> usize {
        named_terms(self.theory).len() + self.quoted().len()
    }

    /// Gives a variable of some solutions the triple term that has some
    /// parts under each, and drops the solutions under which no triple term
    /// has them. The memory of those solutions stays held beside that of the
    /// result.
    ///
    /// Each call lists the triple terms and sorts them.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation.
    pub fn construct(
        &self,
        solutions: &Solutions,
        [subject, predicate, object]: Construction,
        variable: u32,
        meter: &mut dyn Meter,
    ) -> Result<Solutions, Halt> {
        let mut records = Records::new(4);
        for (id, parts) in self.structures() {
            let [subject, predicate, object] = parts;
            records.push(&[subject, predicate, object, id], meter)?;
        }
        let sorted = records.sort(meter)?;
        let mut first = |group: &[u64], _: &mut _| group.first().copied().ok_or(FAULT);
        let (run, kept) = sorted.run(&[], 0, &mut first, meter)?;
        let numbers = bytes_of::<u64>(kept.capacity());
        let listed = sorted.memory().saturating_add(numbers);
        drop((sorted, kept));
        meter.release(Quantity::Memory, listed);
        let pattern = [subject, predicate, object, Slot::Variable(variable)];
        let found = solutions.extend(&pattern, &[&run], meter)?;
        let bytes = run.memory();
        drop(run);
        meter.release(Quantity::Memory, bytes);
        Ok(found)
    }

    /// The id that the first of the next new witnesses gets. The others
    /// follow it.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Failed`] when the ids are used up.
    pub fn next(&self) -> Result<u32, Halt> {
        u32::try_from(self.issued()).map_err(|_overflow| Halt::Failed(Mismatch::Length))
    }

    const fn issued(&self) -> usize {
        let dictionary = &self.passes.state.dictionary;
        dictionary.constants.len() + dictionary.witnesses.len()
    }

    /// Opens the next pass as [`Instance::add`] does, with some triple terms
    /// that rules built among the new witnesses. Each is listed by its id, in
    /// the order of the ids, and by those of its parts, which no other has. A
    /// refused reservation adds nothing.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Instance::add`].
    pub fn add_built(
        &mut self,
        witnesses: &[Digest],
        quoted: &[(u32, [u32; 3])],
        rows: &Given<'_>,
        meter: &mut dyn Meter,
    ) -> Result<(), Halt> {
        let listed = &mut self.passes.state.dictionary.quoted;
        grow(listed, quoted.len(), meter)?;
        self.add(witnesses, rows, meter)?;
        let listed = &mut self.passes.state.dictionary.quoted;
        listed.extend_from_slice(quoted);
        Ok(())
    }

    /// Opens the next pass with some new witnesses, by their identities in
    /// the order of their ids, and some rows, each of the relation of an
    /// atom. A row that holds already, or that an earlier one of them gives,
    /// adds no fact.
    ///
    /// The witnesses and the rows are added together. A refused reservation
    /// adds none of them.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation and
    /// [`Halt::Failed`] for a row that does not fit its relation and when
    /// the ids do not suffice.
    pub fn add(
        &mut self,
        witnesses: &[Digest],
        rows: &Given<'_>,
        meter: &mut dyn Meter,
    ) -> Result<(), Halt> {
        let fault = Halt::Failed(Mismatch::Length);
        meter.reserve((rows.len() as u64).saturating_add(witnesses.len() as u64))?;
        // The greatest id stands for no value.
        let end = self.issued().saturating_add(witnesses.len());
        if u32::try_from(end).is_err() {
            return Err(fault);
        }
        let mut scratch = Scratch::default();
        let nodes = self.program.nodes.len();
        let listed = map_bytes::<(usize, Vec<usize>)>(rows.len().min(nodes));
        // A list that doubles holds at most three times its entries.
        let numbers = bytes_of::<usize>(rows.len()).saturating_mul(4);
        scratch.hold(listed.saturating_add(numbers), meter)?;
        let mut listed: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (number, (pattern, _)) in rows.iter().enumerate() {
            listed.entry(pattern.node).or_default().push(number);
        }
        let mut first = self.passes.state.facts.len();
        let mut taken = Vec::new();
        scratch.grow(&mut taken, nodes, meter)?;
        scratch.hold(bytes_of::<Vec<Entry>>(nodes), meter)?;
        for (node, extent) in self.passes.state.extents.iter().enumerate() {
            let numbers = listed.remove(&node).unwrap_or_default();
            let (run, entries) = self.enter(node, (witnesses, rows), &numbers, first, meter)?;
            first = first.saturating_add(entries.len());
            // Every relation takes a run, so that no newest run holds rows
            // of the pass before.
            taken.push((extent.rows.push(run, meter)?, entries));
        }
        let passes = &mut *self.passes;
        let new = first.saturating_sub(passes.state.facts.len());
        grow(&mut passes.state.facts, new, meter)?;
        grow(&mut passes.starts, 1, meter)?;
        let issued = &mut passes.state.dictionary.witnesses;
        grow(issued, witnesses.len(), meter)?;
        // Every step is reserved, so the pass opens whole.
        self.join(meter);
        let passes = &mut *self.passes;
        passes.starts.push(passes.state.facts.len());
        let mut added = Vec::with_capacity(nodes);
        for (extent, (push, entries)) in passes.state.extents.iter_mut().zip(taken) {
            extent.rows.install(push, meter);
            added.push(entries);
        }
        for entries in added {
            passes.state.record(entries, meter);
        }
        let dictionary = &mut passes.state.dictionary;
        dictionary.witnesses.extend_from_slice(witnesses);
        passes.given = passes.given.saturating_add(rows.len());
        passes.state.stratum = 0;
        // Past the seed, a rule that reads no row is not applied again.
        passes.state.commit = SETTLED + 1;
        scratch.end(meter);
        Ok(())
    }

    /// The facts of the given rows of one relation that do not hold yet, and
    /// their run. The first fact has the number `first`.
    fn enter(
        &self,
        node: usize,
        (witnesses, rows): (&[Digest], &Given<'_>),
        numbers: &[usize],
        first: usize,
        meter: &mut dyn Meter,
    ) -> Result<(Run, Vec<Entry>), Halt> {
        let fault = Halt::Failed(Mismatch::Length);
        let row = |&number: &usize| rows.get(number).map(|(_, row)| &**row);
        let atom = numbers.first().and_then(|&number| rows.get(number));
        let Some(arity) = atom.map(|(pattern, _)| pattern.slots().len()) else {
            return Ok((Run::default(), Vec::new()));
        };
        let mut records = Records::new(arity);
        for number in numbers {
            let row = row(number).filter(|row| row.len() == arity).ok_or(fault)?;
            records.push(row, meter)?;
        }
        let extent = self.passes.state.extents.get(node).ok_or(fault)?;
        let mut scratch = Scratch::default();
        let held = runs(&extent.rows, &mut scratch, meter)?;
        let sorted = records.sort(meter)?;
        let (run, kept) = sorted.run(&held, first as u64, &mut earliest(fault), meter)?;
        meter.release(Quantity::Memory, sorted.memory());
        drop(sorted);
        let issued = self.issued();
        let identity = |&id: &u32| {
            let new = usize::try_from(id)
                .ok()
                .and_then(|id| id.checked_sub(issued));
            new.map_or_else(
                || self.identity(id),
                |place| witnesses.get(place).copied().ok_or(fault),
            )
        };
        let mut entries = room(kept.len(), meter)?;
        let keys = bytes_of::<Digest>(arity).saturating_mul(kept.len() as u64);
        meter.hold(Quantity::Memory, keys)?;
        let numbers_held = bytes_of::<u64>(kept.capacity());
        for number in kept {
            let place = usize::try_from(number).ok();
            let number = place.and_then(|at| numbers.get(at)).ok_or(fault)?;
            let row = row(number).ok_or(fault)?;
            meter.reserve(2_u64.saturating_add(row.len() as u64))?;
            entries.push(Entry {
                node,
                key: listed(row.iter().map(identity))?.into(),
                origin: Origin::Given(self.passes.given.saturating_add(*number)),
            });
        }
        meter.release(Quantity::Memory, numbers_held);
        scratch.end(meter);
        Ok((run, entries))
    }

    /// How each fact came to hold, in the order of their numbers. A fact
    /// rests only on facts before it. The capacity of the list is held as
    /// memory.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation.
    pub fn grounds(&self, meter: &mut dyn Meter) -> Result<Vec<Ground<'_>>, Halt> {
        let mut reader = Reader::new(self.theory, meter);
        reader.meter.reserve(self.passes.state.facts.len() as u64)?;
        let listed = bytes_of::<Ground<'_>>(self.passes.state.facts.len());
        reader.meter.hold(Quantity::Memory, listed)?;
        let mut stating = Witnesses::new();
        let mut grounds = Vec::with_capacity(self.passes.state.facts.len());
        for entry in self.passes.state.facts.iter().flatten() {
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
        forget(stating, reader.meter);
        reader.end();
        Ok(grounds)
    }

    /// The rows of every signed relation that has one, each with the pass
    /// that added it. The relations are in the order of their content. The
    /// list and each table, at [`ChaseTable::memory`], are held as memory,
    /// and their entries as bytes of evidence.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation.
    pub fn tables<'m>(&self, meter: &mut (dyn Meter + 'm)) -> Result<Box<[ChaseTable]>, Halt> {
        self.listed_tables(true, meter)
    }

    /// The tables of [`Instance::tables`] for a reader that states no
    /// evidence of them. They are held as memory alone.
    ///
    /// # Errors
    ///
    /// Returns [`Halt::Stopped`] when the meter refuses a reservation.
    pub fn working_tables<'m>(
        &self,
        meter: &mut (dyn Meter + 'm),
    ) -> Result<Box<[ChaseTable]>, Halt> {
        self.listed_tables(false, meter)
    }

    fn listed_tables<'m>(
        &self,
        stated: bool,
        meter: &mut (dyn Meter + 'm),
    ) -> Result<Box<[ChaseTable]>, Halt> {
        let mut memory = Scratch::default();
        let number = self.program.nodes.len();
        // The tables move to a space of their own number.
        memory.hold(bytes_of::<[ChaseTable; 2]>(number), meter)?;
        let mut tables = Vec::with_capacity(number);
        for (&(sign, relation), extent) in self.program.nodes.iter().zip(&self.passes.state.extents)
        {
            meter.reserve(1)?;
            let number = extent.rows.runs().map(Run::len).sum::<u64>();
            let number = usize::try_from(number).map_err(|_overflow| FAULT)?;
            memory.hold(bytes_of::<ChaseRow>(number), meter)?;
            let (mut rows, mut filled) = (Vec::with_capacity(number), false);
            let mut read =
                |row: &[u32], fact: u64, meter: &mut (dyn Meter + 'm)| -> Result<(), Halt> {
                    let entries = 1_u64.saturating_add(row.len() as u64);
                    meter.reserve(entries)?;
                    if stated {
                        if !filled {
                            // The table of the first row is an entry of its own.
                            meter.hold(Quantity::ProofBytes, proof_size(1, 0))?;
                            filled = true;
                        }
                        meter.hold(Quantity::ProofBytes, proof_size(entries, 0))?;
                    }
                    memory.hold(bytes_of::<Value>(row.len()), meter)?;
                    let values = listed(row.iter().map(|&id| self.value(id)))?;
                    let begun = self
                        .passes
                        .starts
                        .partition_point(|&start| start as u64 <= fact);
                    rows.push(ChaseRow {
                        values: values.into(),
                        pass: u32::try_from(begun.saturating_sub(1)).unwrap_or(u32::MAX),
                    });
                    Ok(())
                };
            for run in extent.rows.runs() {
                run.each(&mut read, meter)?;
            }
            if !rows.is_empty() {
                tables.push(ChaseTable {
                    sign,
                    relation,
                    rows: rows.into(),
                });
            }
        }
        let tables: Box<[ChaseTable]> = tables.into();
        let rows = tables.iter().map(ChaseTable::memory).sum::<u64>();
        let kept = bytes_of::<ChaseTable>(tables.len()).saturating_add(rows);
        memory.keep(0, kept, meter);
        Ok(tables)
    }
}
