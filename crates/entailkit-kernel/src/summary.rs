// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check of model-summarizing acyclicity.
//!
//! The certificate lists the rows of a model of the rules that hold a
//! witness. The check adds every row over the constants of the rules,
//! whatever the certificate says. It then
//! passes over the rules against these rows and compares ranks. It adds no
//! row that a rule asks for and looks for no cycle.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::{Digest, bytes_of, gather_bytes, map_bytes};
use entailkit_evidence::{Summarized, SummaryTable, SummaryValue, Uncertain, Value};
use entailkit_ir::Operand;
use entailkit_terms::TermId;

use crate::chase::{Held, Law, Node, Rows, Tables, Ways, at, laws};
use crate::{Reader, Refusal, count};

/// A row over constants alone, with its relation.
type Critical = (Node, Box<[Value]>);

/// The arity of each signed relation that some body reads.
type Read = BTreeMap<Node, usize>;

/// Checks a summary of the rules.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    witnesses: &[Summarized],
    tables: &[SummaryTable],
) -> Result<(), Refusal> {
    let laws = laws(reader)?;
    let created = created(reader, &laws, witnesses)?;
    let atoms = laws.iter().map(|law| law.body.len()).sum();
    reader.hold(gather_bytes::<(Node, usize)>(atoms))?;
    let bodies = laws.iter().flat_map(|law| &law.body);
    let read: Read = bodies
        .map(|atom| (atom.node, atom.operands.len()))
        .collect();
    // The value for the other constants comes after those of the witnesses.
    let other = Value::Witness(count(witnesses.len()));
    let critical = critical(reader, &laws, &read, other)?;
    let listed = listed(reader, &read, witnesses.len(), tables)?;
    // Each relation has a map of its rows, whose first node is its own.
    let number = critical.len().saturating_add(listed.len());
    let first = map_bytes::<(&[Value], Held)>(1).saturating_mul(read.len() as u64);
    reader.hold(first.saturating_add(map_bytes::<(&[Value], Held)>(number)))?;
    reader.hold(map_bytes::<(Node, Rows<'_>)>(read.len()))?;
    let mut held = Tables::new();
    for (node, row) in &critical {
        let rows = held.entry(*node).or_default();
        rows.insert(row, Held::summary(0, 0));
    }
    for (node, row, (table, place)) in &listed {
        let rows = held.entry(*node).or_default();
        if rows.insert(row, Held::summary(*table, *place)).is_some() {
            let (table, row) = (*table, *place);
            return Err(Uncertain::Row { table, row }.into());
        }
    }
    let mark = reader.mark();
    for ((rule, law), created) in (0_u32..).zip(&laws).zip(&created) {
        let model = Model {
            read: &read,
            witnesses,
            tables: &held,
        };
        model.satisfies(reader, (rule, law), created)?;
        reader.rewind(mark);
    }
    Ok(())
}

/// The entry of each existential variable of each rule.
fn created(
    reader: &mut Reader<'_>,
    laws: &[Law],
    witnesses: &[Summarized],
) -> Result<Vec<Vec<u32>>, Refusal> {
    reader.hold(map_bytes::<((Digest, u32), u32)>(witnesses.len()))?;
    let mut entries = BTreeMap::new();
    for (entry, held) in witnesses.iter().enumerate() {
        reader.meter.reserve(1)?;
        let entry = count(entry);
        let law = at(laws, held.rule);
        let law = law.filter(|law| (held.variable as usize) < law.width - law.universals);
        let known = law.map(|law| (law.identity, held.variable));
        if known.is_none_or(|key| entries.insert(key, entry).is_some()) {
            return Err(Uncertain::Reach { entry }.into());
        }
    }
    let number = laws.iter().map(|law| law.width - law.universals).sum();
    reader.hold(bytes_of::<Vec<u32>>(laws.len()).saturating_add(bytes_of::<u32>(number)))?;
    let mut created = Vec::with_capacity(laws.len());
    for (rule, law) in (0_u32..).zip(laws) {
        let number = law.width - law.universals;
        let mut own = Vec::with_capacity(number);
        for variable in 0..count(number) {
            reader.meter.reserve(1)?;
            let entry = entries.get(&(law.identity, variable)).copied();
            own.push(entry.ok_or(Uncertain::Unreached { rule, variable })?);
        }
        created.push(own);
    }
    Ok(created)
}

/// Every row over the constants of the rules, of each relation that a body
/// reads. One of them stands for all constants that no rule holds, because
/// an atom that reads such a constant also reads any other. Rules without a
/// constant get one value for these. The number of the rows is charged before the
/// first is made.
fn critical(
    reader: &mut Reader<'_>,
    laws: &[Law],
    read: &Read,
    other: Value,
) -> Result<Vec<Critical>, Refusal> {
    let atoms = || laws.iter().flat_map(|law| law.body.iter().chain(&law.head));
    let operands = atoms().map(|atom| atom.operands.len()).sum();
    reader.meter.reserve(operands as u64)?;
    let sets = gather_bytes::<TermId>(operands);
    reader.hold(sets.saturating_add(bytes_of::<Value>(operands.saturating_add(1))))?;
    let constant = |operand: &Operand| match *operand {
        Operand::Constant(term) => Some(term),
        Operand::Variable(_) => None,
    };
    let operands = atoms().flat_map(|atom| &atom.operands);
    let constants: BTreeSet<TermId> = operands.filter_map(constant).collect();
    let mut domain = Vec::with_capacity(constants.len() + 1);
    domain.extend(constants.into_iter().map(Value::Constant));
    if domain.is_empty() {
        domain.push(other);
    }
    let mut number = 0_usize;
    for &arity in read.values() {
        let rows = domain.len().saturating_pow(count(arity));
        let cost = (rows as u64).saturating_mul((arity as u64).saturating_add(1));
        reader.meter.reserve(cost)?;
        reader.hold((rows as u64).saturating_mul(bytes_of::<Value>(arity)))?;
        number = number.saturating_add(rows);
    }
    let widest = read.values().copied().max().unwrap_or_default();
    reader.hold(bytes_of::<Critical>(number).saturating_add(bytes_of::<usize>(widest)))?;
    let mut rows = Vec::with_capacity(number);
    for (&node, &arity) in read {
        let mut places = vec![0_usize; arity];
        loop {
            let row = places.iter().filter_map(|&place| domain.get(place));
            rows.push((node, row.copied().collect()));
            // The next word of the places, the last place first.
            let open = places.iter().rposition(|&place| place + 1 < domain.len());
            let Some(open) = open else { break };
            for (at, place) in places.iter_mut().enumerate().skip(open) {
                *place = if at == open { *place + 1 } else { 0 };
            }
        }
    }
    Ok(rows)
}

/// A listed row with its relation and its place in the certificate.
type Listed = (Node, Box<[Value]>, (u32, u32));

/// Reads the rows that a certificate lists.
fn listed(
    reader: &mut Reader<'_>,
    read: &Read,
    witnesses: usize,
    tables: &[SummaryTable],
) -> Result<Vec<Listed>, Refusal> {
    let number = tables.iter().map(|table| table.rows.len()).sum();
    reader.hold(bytes_of::<Listed>(number))?;
    let mut listed = Vec::with_capacity(number);
    for (table, held) in tables.iter().enumerate() {
        reader.meter.reserve(1)?;
        let table = count(table);
        let node = (held.sign, held.relation);
        let arity = read.get(&node);
        if arity.is_none() {
            return Err(Uncertain::Row { table, row: 0 }.into());
        }
        for (place, row) in held.rows.iter().enumerate() {
            reader.meter.reserve((row.len() as u64).saturating_add(1))?;
            reader.hold(bytes_of::<Value>(row.len()))?;
            let place = (table, count(place));
            let mut created = false;
            let mut foreign = arity != Some(&row.len());
            let value = |value: &SummaryValue| match *value {
                SummaryValue::Constant(term) => Value::Constant(term),
                SummaryValue::Other => Value::Witness(count(witnesses)),
                SummaryValue::Witness(entry) => {
                    created = true;
                    foreign |= entry as usize >= witnesses;
                    Value::Witness(entry)
                }
            };
            let row: Box<[Value]> = row.iter().map(value).collect();
            if foreign || !created {
                let (table, row) = place;
                return Err(Uncertain::Row { table, row }.into());
            }
            listed.push((node, row, place));
        }
    }
    Ok(listed)
}

/// The rows of a summary, which are to be a model of the rules.
struct Model<'a> {
    read: &'a Read,
    witnesses: &'a [Summarized],
    tables: &'a Tables<'a>,
}

impl Model<'_> {
    /// The entry of a value that stands for witnesses.
    fn entry(&self, value: Value) -> Option<(u32, &Summarized)> {
        match value {
            Value::Witness(entry) => Some(entry).zip(at(self.witnesses, entry)),
            // No rule of a theory with a summary builds a triple term.
            Value::Constant(_) | Value::Quoted(_) => None,
        }
    }

    /// Checks one rule for every way its body holds.
    ///
    /// A row with no witness is in the summary, because every constant of a
    /// head is one of the rules. A row of a relation that no body reads is of
    /// no consequence.
    fn satisfies(
        &self,
        reader: &mut Reader<'_>,
        (rule, law): (u32, &Law),
        created: &[u32],
    ) -> Result<(), Refusal> {
        let bound = bytes_of::<Option<Value>>(law.width).saturating_mul(2);
        reader.hold(bound.saturating_add(Ways::memory(&law.body)))?;
        let mut binding = vec![None; law.width];
        let mut ways = Ways::open(&law.body, self.tables, u32::MAX);
        while ways.next(reader, &mut binding)?.is_some() {
            reader.meter.reserve(law.width as u64)?;
            let mut values: Vec<Value> = Vec::with_capacity(law.width);
            values.extend(binding.iter().copied().flatten());
            values.extend(created.iter().map(|&entry| Value::Witness(entry)));
            for &variable in &law.frontier {
                let value = values.get(variable).copied();
                let Some((entry, held)) = value.and_then(|value| self.entry(value)) else {
                    continue;
                };
                for &above in created {
                    reader.meter.reserve(1)?;
                    let above = at(self.witnesses, above);
                    if above.is_none_or(|above| above.rank <= held.rank) {
                        return Err(Uncertain::Precedence { entry, rule }.into());
                    }
                }
            }
            for head in &law.head {
                if !self.read.contains_key(&head.node) {
                    continue;
                }
                let mark = reader.mark();
                let row = head.under(reader, &values)?;
                let entry = row.iter().find_map(|&value| self.entry(value));
                if let Some((entry, _)) = entry {
                    let rows = self.tables.get(&head.node);
                    if rows.is_none_or(|rows| !rows.contains_key(&*row)) {
                        return Err(Uncertain::Escape { entry, rule }.into());
                    }
                }
                drop(row);
                reader.rewind(mark);
            }
        }
        Ok(())
    }
}
