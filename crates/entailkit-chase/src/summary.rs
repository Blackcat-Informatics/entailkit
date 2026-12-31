// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The search for a certificate of model-summarizing acyclicity.
//!
//! One constant stands for all witnesses of an existential variable. The
//! evaluation starts from the critical instance: every row over the
//! constants of the rules. A constant of no rule needs no value of its own.
//! An atom that reads it reads every constant, so any one of the rules stands
//! for it, and rules without a constant get one value. The rounds of
//! `entailkit-datalog` close the rows under the rules with no existential
//! variable, and each way the body of another rule holds adds its head with
//! the constants of its variables. The values are finitely many, so this
//! ends. A constant needs another when the other stands for a value that its
//! rule is fired with. The rules are accepted when none needs itself.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{Digest, Quantity, Scratch, bytes_of, listed};
use entailkit_datalog::{Halt, Instance, Passes, Pattern};
use entailkit_evidence::{
    Argument, Criterion, Mismatch, Refusals, Summarized, SummaryTable, SummaryValue, Unsupported,
    Value, witness_identity,
};
use entailkit_ir::{PreparedTheory, Sign, SignedAtom};
use entailkit_relations::{Slot, Solutions};
use entailkit_terms::SymbolId;

use crate::acyclicity::Desk;
use crate::cycles::Steps;
use crate::triggers::{Law, laws};

const FAULT: Halt = Halt::Failed(Mismatch::Length);

/// A relation read with one sign.
type Node = (Sign, SymbolId);

/// Rows that open a pass, each of the relation of an atom.
type Rows<'r> = Vec<(&'r Pattern, Box<[u32]>)>;

/// Argues from a summary of the rules that their chase ends, or records the
/// rule at which it does not show that.
pub(crate) fn argue(
    theory: &PreparedTheory,
    refusals: &mut Refusals,
    desk: &mut Desk<'_>,
) -> Result<Argument, Halt> {
    let mut passes = Passes::default();
    let argument = summarized(theory, &mut passes, desk);
    if let Err(Halt::Unsupported(Unsupported::Uncertified { rule })) = argument {
        refusals.record(Criterion::ModelSummarizingAcyclicity, rule);
    }
    desk.meter.release(Quantity::Facts, passes.facts());
    desk.meter.release(Quantity::Memory, passes.memory());
    argument
}

fn summarized(
    theory: &PreparedTheory,
    passes: &mut Passes,
    desk: &mut Desk<'_>,
) -> Result<Argument, Halt> {
    let mut instance = Instance::open(theory, &[], passes, desk.meter)?;
    instance.close(desk.meter)?;
    let laws = laws(theory, &mut instance, &mut desk.memory, desk.meter)?;
    let domain = Domain::read(theory, &mut instance, desk)?;
    let mut summary = Summary::open(theory, &laws, &domain, instance.next()?, desk)?;
    // A rule with an empty body fires in the first pass alone, so the first
    // round comes before the critical rows.
    let mut held = Scratch::default();
    let mut rows = summary.fired(&mut instance, &mut held, desk)?;
    domain.critical(summary.other, &mut rows, &mut held, desk)?;
    let mut issued = summary.identities(desk)?;
    while !rows.is_empty() {
        instance.add(&issued, &rows, desk.meter)?;
        issued.clear();
        drop(rows);
        held.end(desk.meter);
        held = Scratch::default();
        instance.close(desk.meter)?;
        rows = summary.fired(&mut instance, &mut held, desk)?;
        // Rules that are refused are not evaluated to the end.
        summary.ranks(desk)?;
    }
    held.end(desk.meter);
    let ranks = summary.ranks(desk)?;
    let tables = summary.tables(&instance, desk)?;
    instance.end(desk.meter);
    let created = summary.created.iter().zip(ranks);
    let witnesses = created.map(|(&(law, variable), rank)| Summarized {
        rule: law.rule,
        variable,
        rank,
    });
    desk.memory
        .hold(bytes_of::<Summarized>(summary.created.len()), desk.meter)?;
    Ok(Argument::Summary {
        witnesses: witnesses.collect(),
        tables: tables.into(),
    })
}

/// The constants of the rules and the relations that their bodies read.
struct Domain {
    constants: BTreeSet<u32>,
    read: BTreeMap<Node, Pattern>,
}

impl Domain {
    fn read(
        theory: &PreparedTheory,
        instance: &mut Instance<'_>,
        desk: &mut Desk<'_>,
    ) -> Result<Self, Halt> {
        let mut domain = Self {
            constants: BTreeSet::new(),
            read: BTreeMap::new(),
        };
        for rule in theory.rules() {
            let width = rule.variables.len();
            let atoms = rule.body.iter().map(|atom| (atom, true));
            let atoms = atoms.chain(rule.head.iter().map(|atom| (atom, false)));
            for (atom, read) in atoms {
                let pattern = instance.pattern(atom, width, desk.meter)?;
                for slot in pattern.slots() {
                    if let Slot::Constant(id) = *slot
                        && !domain.constants.contains(&id)
                    {
                        let number = domain.constants.len();
                        desk.memory.enter::<u32, _>(number, desk.meter)?;
                        domain.constants.insert(id);
                    }
                }
                let node = node(atom);
                if read && !domain.read.contains_key(&node) {
                    let number = domain.read.len();
                    desk.memory
                        .enter::<(Node, Pattern), _>(number, desk.meter)?;
                    domain.read.insert(node, pattern);
                }
            }
        }
        Ok(domain)
    }

    /// Adds every row over the constants, or over one value where the rules
    /// have none. Their number is reserved before the first is made.
    fn critical<'r>(
        &'r self,
        other: u32,
        rows: &mut Rows<'r>,
        held: &mut Scratch,
        desk: &mut Desk<'_>,
    ) -> Result<(), Halt> {
        let most = self.constants.len().saturating_add(1);
        held.hold(bytes_of::<u32>(most), desk.meter)?;
        let mut domain = Vec::with_capacity(most);
        domain.extend(&self.constants);
        if domain.is_empty() {
            domain.push(other);
        }
        let values = domain.len();
        for pattern in self.read.values() {
            let arity = pattern.slots().len();
            let exponent = u32::try_from(arity).unwrap_or(u32::MAX);
            let number = values.saturating_pow(exponent);
            let cost = (number as u64).saturating_mul((arity as u64).saturating_add(1));
            desk.meter.reserve(cost)?;
            let boxed = bytes_of::<u32>(arity).saturating_mul(number as u64);
            held.hold(boxed.saturating_add(bytes_of::<usize>(arity)), desk.meter)?;
            held.grow(rows, number, desk.meter)?;
            let mut places = vec![0_usize; arity];
            for _ in 0..number {
                let row = places.iter().filter_map(|&place| domain.get(place));
                rows.push((pattern, row.copied().collect()));
                for place in places.iter_mut().rev() {
                    *place += 1;
                    if *place < values {
                        break;
                    }
                    *place = 0;
                }
            }
        }
        Ok(())
    }
}

const fn node(atom: &SignedAtom) -> Node {
    (atom.sign, atom.relation)
}

/// The rows that a summary holds, and which witness needs which.
struct Summary<'l> {
    laws: &'l [Law],
    /// The relation of each head atom of each rule.
    heads: Vec<Vec<Node>>,
    domain: &'l Domain,
    /// The rule and the ordinal of each existential variable.
    created: Vec<(&'l Law, u32)>,
    /// The number of the first existential variable of each rule.
    firsts: Vec<usize>,
    /// The id of the value for all constants when no rule has one. Those for the
    /// witnesses follow it.
    other: u32,
    /// The rows with a witness that some firing gave.
    given: BTreeSet<(Node, Box<[u32]>)>,
    /// The pairs of witnesses of which the first is needed by the second.
    needs: BTreeSet<(usize, usize)>,
    steps: Steps,
}

impl<'l> Summary<'l> {
    fn open(
        theory: &PreparedTheory,
        laws: &'l [Law],
        domain: &'l Domain,
        other: u32,
        desk: &mut Desk<'_>,
    ) -> Result<Self, Halt> {
        let atoms = laws.iter().map(|law| law.head.len()).sum();
        let number = laws.iter().map(|law| law.width - law.universals).sum();
        let listed = bytes_of::<(Vec<Node>, usize)>(laws.len());
        let listed = listed.saturating_add(bytes_of::<Node>(atoms));
        desk.memory.hold(listed, desk.meter)?;
        desk.memory
            .hold(bytes_of::<(&Law, u32)>(number), desk.meter)?;
        let mut heads = Vec::with_capacity(laws.len());
        let mut firsts = Vec::with_capacity(laws.len());
        let mut created = Vec::with_capacity(number);
        let mut steps = Steps::default();
        for law in laws {
            let rule = usize::try_from(law.rule).ok();
            let rule = rule
                .and_then(|rule| theory.rules().get(rule))
                .ok_or(FAULT)?;
            heads.push(rule.head.iter().map(node).collect());
            firsts.push(created.len());
            for variable in 0..rule.existentials {
                steps.node(desk)?;
                created.push((law, variable));
            }
        }
        Ok(Self {
            laws,
            heads,
            domain,
            created,
            firsts,
            other,
            given: BTreeSet::new(),
            needs: BTreeSet::new(),
            steps,
        })
    }

    /// The identities of the values that are no constants, in the order of
    /// their ids.
    fn identities(&self, desk: &mut Desk<'_>) -> Result<Vec<Digest>, Halt> {
        let number = self.created.len().saturating_add(1);
        desk.meter.reserve(number as u64)?;
        desk.memory.hold(bytes_of::<Digest>(number), desk.meter)?;
        let mut identities = Vec::with_capacity(number);
        // A frontier of its own tells it from the witnesses.
        identities.push(witness_identity(&Digest::of(b""), 0, &[Digest::of(b"")]));
        let created = self.created.iter();
        identities
            .extend(created.map(|(law, variable)| witness_identity(&law.identity, *variable, &[])));
        Ok(identities)
    }

    /// The number of the witness that an id stands for.
    fn witness(&self, id: u32) -> Option<usize> {
        let place = id.checked_sub(self.other)?.checked_sub(1)?;
        usize::try_from(place).ok()
    }

    /// The new rows that the rules give for the ways their bodies hold with
    /// a row of the last pass.
    fn fired(
        &mut self,
        instance: &mut Instance<'_>,
        held: &mut Scratch,
        desk: &mut Desk<'_>,
    ) -> Result<Rows<'l>, Halt> {
        let mut rows = Rows::new();
        let laws = self.laws;
        for (number, law) in laws.iter().enumerate() {
            let batches = instance.matches(&law.body, law.width, desk.meter)?;
            for batch in &batches {
                self.batch((number, law), batch, &mut rows, held, desk)?;
            }
            let listed = bytes_of::<Solutions>(batches.capacity());
            let read = batches.iter().map(Solutions::memory).sum::<u64>();
            desk.meter
                .release(Quantity::Memory, read.saturating_add(listed));
        }
        Ok(rows)
    }

    fn batch(
        &mut self,
        (number, law): (usize, &'l Law),
        batch: &Solutions,
        rows: &mut Rows<'l>,
        held: &mut Scratch,
        desk: &mut Desk<'_>,
    ) -> Result<(), Halt> {
        let first = self.firsts.get(number).copied().ok_or(FAULT)?;
        let own = first..first.saturating_add(law.width - law.universals);
        let start = self.other.checked_add(1).ok_or(FAULT)?;
        let start = u32::try_from(first)
            .ok()
            .and_then(|at| at.checked_add(start));
        let mut probe = batch.probe();
        let mut scratch = Scratch::default();
        scratch.hold(bytes_of::<u32>(law.width), desk.meter)?;
        let mut values = Vec::with_capacity(law.width);
        for at in 0..batch.len() as u64 {
            desk.meter.reserve(law.width as u64)?;
            values.clear();
            for (variable, _) in (0_u32..).zip(0..law.universals) {
                values.push(probe.value(variable, at, desk.meter)?.ok_or(FAULT)?);
            }
            values.extend((start.ok_or(FAULT)?..).take(own.len()));
            for &variable in &law.frontier {
                let value = usize::try_from(variable).ok().and_then(|at| values.get(at));
                let Some(needed) = value.and_then(|&id| self.witness(id)) else {
                    continue;
                };
                for needs in own.clone() {
                    desk.meter.reserve(1)?;
                    if self.needs.contains(&(needed, needs)) {
                        continue;
                    }
                    let known = self.needs.len();
                    desk.memory.enter::<(usize, usize), _>(known, desk.meter)?;
                    self.needs.insert((needed, needs));
                    self.steps.link(needed, (needs, Some(law.rule)), desk)?;
                }
            }
            let nodes = self.heads.get(number).ok_or(FAULT)?;
            for (atom, &node) in law.head.iter().zip(nodes) {
                desk.meter
                    .reserve((atom.slots().len() as u64).saturating_add(1))?;
                let value = |variable| {
                    let at = usize::try_from(variable).ok()?;
                    values.get(at).copied()
                };
                let row = atom.slots().iter().map(|slot| match *slot {
                    Slot::Constant(id) => Some(id),
                    Slot::Variable(variable) => value(variable),
                });
                // A row with no witness is a critical one, and a row that no
                // body reads has no effect.
                let created = |id: Option<u32>| id.and_then(|id| self.witness(id)).is_some();
                if !self.domain.read.contains_key(&node) || !row.clone().any(created) {
                    continue;
                }
                let boxed = bytes_of::<u32>(atom.slots().len());
                scratch.hold(boxed, desk.meter)?;
                let row: Box<[u32]> = row.collect::<Option<Vec<_>>>().ok_or(FAULT)?.into();
                scratch.rewind(bytes_of::<u32>(law.width), desk.meter);
                let key = (node, row);
                if self.given.contains(&key) {
                    continue;
                }
                desk.memory
                    .enter::<(Node, Box<[u32]>), _>(self.given.len(), desk.meter)?;
                desk.memory.hold(boxed, desk.meter)?;
                held.hold(boxed, desk.meter)?;
                held.grow(rows, 1, desk.meter)?;
                rows.push((atom, key.1.clone()));
                self.given.insert(key);
            }
        }
        scratch.end(desk.meter);
        Ok(())
    }

    /// The rank of each witness, unless one needs itself.
    fn ranks(&self, desk: &mut Desk<'_>) -> Result<Vec<u32>, Halt> {
        let mark = desk.memory.held();
        let ranks = self.steps.ranks(desk)?;
        let ranks = ranks.map_err(|rule| Unsupported::Uncertified { rule })?;
        desk.memory.rewind(mark, desk.meter);
        Ok(ranks)
    }

    /// The rows with a witness of each relation that a body reads.
    fn tables(
        &self,
        instance: &Instance<'_>,
        desk: &mut Desk<'_>,
    ) -> Result<Vec<SummaryTable>, Halt> {
        let read = instance.working_tables(desk.meter)?;
        let mut tables = Vec::new();
        for table in &read {
            if !self.domain.read.contains_key(&(table.sign, table.relation)) {
                continue;
            }
            let mut rows: Vec<Box<[SummaryValue]>> = Vec::new();
            for row in &table.rows {
                desk.meter
                    .reserve((row.values.len() as u64).saturating_add(1))?;
                // The value for the other constants was issued first.
                // No rule under a summary builds a triple term.
                let value = |value: &Value| match *value {
                    Value::Constant(term) => Some(SummaryValue::Constant(term)),
                    Value::Witness(0) => Some(SummaryValue::Other),
                    Value::Witness(place) => Some(SummaryValue::Witness(place - 1)),
                    Value::Quoted(_) => None,
                };
                let row = row.values.iter().map(value);
                let created =
                    |value| !matches!(value, Some(SummaryValue::Constant(_) | SummaryValue::Other));
                if !row.clone().any(created) {
                    continue;
                }
                let boxed = bytes_of::<SummaryValue>(row.len());
                desk.memory.hold(boxed, desk.meter)?;
                desk.memory.grow(&mut rows, 1, desk.meter)?;
                rows.push(listed(row.map(|value| value.ok_or(FAULT)))?.into());
            }
            if rows.is_empty() {
                continue;
            }
            // The list moves to a space of its own number.
            let boxes = bytes_of::<Box<[SummaryValue]>>(rows.len());
            desk.memory.hold(boxes, desk.meter)?;
            desk.memory.grow(&mut tables, 1, desk.meter)?;
            tables.push(SummaryTable {
                sign: table.sign,
                relation: table.relation,
                rows: rows.into(),
            });
        }
        let held = read.iter().map(entailkit_evidence::ChaseTable::memory);
        let held = held.sum::<u64>();
        let held = held.saturating_add(bytes_of::<entailkit_evidence::ChaseTable>(read.len()));
        desk.meter.release(Quantity::Memory, held);
        desk.memory
            .hold(bytes_of::<SummaryTable>(tables.len()), desk.meter)?;
        Ok(tables)
    }
}
