// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check of an interpretation.
//!
//! An interpretation gives a table to some signed relations. The check
//! passes once over the tables, once over the claims and once over the
//! rules. It accepts when every row gives each operand of its relation a
//! constant of the type of that operand, every selected asserted claim of a
//! tabled relation is a row, and every rule with a tabled head has a table
//! for each body literal and a head row for each way its body holds.
//! Everything that follows from the selected premises about a tabled
//! relation is then a row, so a question that is not a row does not follow.

use alloc::collections::{BTreeMap, BTreeSet, btree_set};
use alloc::vec;
use alloc::vec::Vec;

use entailkit_core::Quantity;
use entailkit_evidence::{Interpretation, Meter, Mismatch, Unsupported};
use entailkit_ir::{Force, Operand, PreparedTheory, Query, Rule, Sign};
use entailkit_terms::{SymbolId, Term, TermId, Type, TypeId};

use crate::judgment::Finding;
use crate::{Reader, Refusal, count};

/// The rows of one signed relation.
pub(crate) type Rows<'a> = BTreeSet<&'a [TermId]>;

/// The tables of an interpretation by signed relation.
pub(crate) type Tables<'a> = BTreeMap<(Sign, SymbolId), Rows<'a>>;

/// Checks that an interpretation satisfies the selected premises and the
/// rules, and returns the signs the question fails with.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    question: &Query,
    interpretation: &Interpretation,
) -> Result<Finding, Refusal> {
    let tables = satisfied(reader, interpretation)?;
    let goal = reader.goal(question)?;
    let fails = |sign| {
        tables
            .get(&(sign, question.relation))
            .is_some_and(|rows| !rows.contains(&*goal))
    };
    let (positive, negative) = (fails(Sign::Positive), fails(Sign::Negative));
    if positive || negative {
        Ok(Finding::Fails { positive, negative })
    } else {
        Err(Mismatch::Holds.into())
    }
}

/// Checks that an interpretation satisfies the selected premises and the
/// rules, and returns its tables.
pub(crate) fn satisfied<'a>(
    reader: &mut Reader<'_>,
    interpretation: &'a Interpretation,
) -> Result<Tables<'a>, Refusal> {
    let mut tables = Tables::new();
    for (position, table) in interpretation.tables.iter().enumerate() {
        reader.meter.reserve(1)?;
        let position = count(position);
        let operands = signature(reader, position, table.relation)?;
        let rows = tables.entry((table.sign, table.relation)).or_default();
        for (row, entries) in table.rows.iter().enumerate() {
            reader
                .meter
                .reserve(1_u64.saturating_add(entries.len() as u64))?;
            well_formed(reader.theory, position, count(row), &operands, entries)?;
            rows.insert(&**entries);
        }
    }
    premises(reader, &tables)?;
    let theory = reader.theory;
    for (position, rule) in theory.rules().iter().enumerate() {
        reader.meter.reserve(1)?;
        if let Some(law) = Law::read(reader, &tables, count(position), rule)? {
            law.closed(reader.meter)?;
        }
    }
    Ok(tables)
}

/// The types of the operands of the relation a table names: the argument
/// types of the type of its symbol, which ends in the type of propositions.
pub(crate) fn signature(
    reader: &mut Reader<'_>,
    table: u32,
    relation: SymbolId,
) -> Result<Vec<TypeId>, Refusal> {
    let terms = reader.theory.terms();
    let mut operands = Vec::new();
    let mut ty = terms.symbol_type(relation)?;
    loop {
        match terms.ty(ty)? {
            Type::Prop => return Ok(operands),
            Type::Base(_) => return Err(Mismatch::Table { table }.into()),
            Type::Arrow { argument, result } => {
                reader.meter.reserve(1)?;
                operands.push(argument);
                ty = result;
            }
        }
    }
}

/// Checks that a row gives each operand of its relation a constant of the
/// type of that operand.
pub(crate) fn well_formed(
    theory: &PreparedTheory,
    table: u32,
    row: u32,
    operands: &[TypeId],
    entries: &[TermId],
) -> Result<(), Refusal> {
    if entries.len() != operands.len() {
        return Err(Mismatch::Row {
            table,
            row,
            expected: count(operands.len()),
            found: count(entries.len()),
        }
        .into());
    }
    let terms = theory.terms();
    for ((operand, &entry), &ty) in (0_u32..).zip(entries).zip(operands) {
        let constant = matches!(terms.term(entry)?, Term::Const(_));
        if !constant || terms.type_of(entry)? != ty {
            return Err(Mismatch::Entry {
                table,
                row,
                operand,
            }
            .into());
        }
    }
    Ok(())
}

/// Checks that every selected asserted claim of a tabled relation is a row
/// of its table.
fn premises(reader: &mut Reader<'_>, tables: &Tables<'_>) -> Result<(), Refusal> {
    let theory = reader.theory;
    for (position, claim) in theory.claims().iter().enumerate() {
        reader.meter.reserve(1)?;
        if claim.force != Force::Asserted || !reader.scopes.contains(&claim.scope) {
            continue;
        }
        let Some(rows) = tables.get(&(claim.content.sign, claim.content.relation)) else {
            continue;
        };
        let fact = reader.instance(&claim.content, &[])?;
        if !rows.contains(&*fact.arguments) {
            return Err(Mismatch::Asserted {
                claim: count(position),
            }
            .into());
        }
    }
    Ok(())
}

/// One rule whose head relation has a table, read against the tables.
struct Law<'a> {
    rule: u32,
    variables: usize,
    body: Vec<(Vec<Operand>, &'a Rows<'a>)>,
    head: Vec<Operand>,
    holds: &'a Rows<'a>,
}

/// One body literal during the enumeration of the ways a body holds.
struct Frame<'a> {
    pattern: &'a [Operand],
    rows: btree_set::Iter<'a, &'a [TermId]>,
    /// The variables the current row of this literal bound.
    bound: Vec<usize>,
}

impl<'a> Law<'a> {
    /// Reads a rule, or returns `None` when its head relation has no
    /// table: the interpretation says nothing about what the rule
    /// concludes.
    fn read(
        reader: &mut Reader<'_>,
        tables: &'a Tables<'a>,
        rule: u32,
        law: &Rule,
    ) -> Result<Option<Self>, Refusal> {
        let head = crate::head(law, rule)?;
        let Some(holds) = tables.get(&(head.sign, head.relation)) else {
            return Ok(None);
        };
        let width = count(law.variables.len());
        reader.meter.reserve(law.body.len() as u64)?;
        let mut body = Vec::with_capacity(law.body.len());
        for (literal, atom) in law.body.iter().enumerate() {
            let Some(rows) = tables.get(&(atom.sign, atom.relation)) else {
                let literal = count(literal);
                return Err(Mismatch::Slice { rule, literal }.into());
            };
            body.push((reader.pattern(atom, width)?, rows));
        }
        Ok(Some(Self {
            rule,
            variables: law.variables.len(),
            body,
            head: reader.pattern(head, width)?,
            holds,
        }))
    }

    /// Checks that the head is a row for every way the body holds.
    fn closed(&self, meter: &mut dyn Meter) -> Result<(), Refusal> {
        meter.reserve(self.variables as u64)?;
        let mut binding: Vec<Option<TermId>> = vec![None; self.variables];
        let mut frames: Vec<Frame<'_>> = Vec::new();
        let mut descend = true;
        loop {
            if descend {
                match self.body.get(frames.len()) {
                    Some((pattern, rows)) => frames.push(Frame {
                        pattern,
                        rows: rows.iter(),
                        bound: Vec::new(),
                    }),
                    None => self.concluded(meter, &binding)?,
                }
            }
            let Some(frame) = frames.last_mut() else {
                return Ok(());
            };
            for variable in frame.bound.drain(..) {
                if let Some(slot) = binding.get_mut(variable) {
                    *slot = None;
                }
            }
            let Some(row) = frame.rows.next() else {
                frames.pop();
                descend = false;
                continue;
            };
            meter.reserve(1_u64.saturating_add(row.len() as u64))?;
            meter.hold(Quantity::Joins, 1)?;
            descend = matches(frame.pattern, row, &mut binding, &mut frame.bound);
        }
    }

    /// Checks that the head under one binding is a row.
    fn concluded(&self, meter: &mut dyn Meter, binding: &[Option<TermId>]) -> Result<(), Refusal> {
        meter.reserve(1_u64.saturating_add(self.head.len() as u64))?;
        let mut arguments = Vec::with_capacity(self.head.len());
        for operand in &self.head {
            arguments.push(match *operand {
                Operand::Constant(term) => term,
                Operand::Variable(variable) => value(self.rule, variable, binding)?,
            });
        }
        if self.holds.contains(arguments.as_slice()) {
            Ok(())
        } else {
            Err(Mismatch::Law { rule: self.rule }.into())
        }
    }
}

/// The value a binding gives a variable of the head of a rule.
///
/// Admission lets a head use a universal variable only when the body does,
/// and every way the body holds binds the variables of the body. The refusal
/// is a guard that no admitted theory reaches.
pub(crate) fn value(
    rule: u32,
    variable: u32,
    binding: &[Option<TermId>],
) -> Result<TermId, Refusal> {
    let place = usize::try_from(variable).ok();
    let value = place.and_then(|at| binding.get(at)).copied().flatten();
    let part = Unsupported::Variable { rule, variable };
    value.ok_or_else(|| Mismatch::Unsupported(part).into())
}

/// Extends a binding so that a body literal reads as a row of its
/// relation, and records the variables it binds. Returns whether the
/// literal can read as the row. A row has one entry for each operand of the
/// literal, because both have the operands of the relation.
pub(crate) fn matches(
    pattern: &[Operand],
    row: &[TermId],
    binding: &mut [Option<TermId>],
    bound: &mut Vec<usize>,
) -> bool {
    for (operand, &value) in pattern.iter().zip(row) {
        match *operand {
            Operand::Constant(term) => {
                if term != value {
                    return false;
                }
            }
            Operand::Variable(variable) => {
                let Ok(at) = usize::try_from(variable) else {
                    return false;
                };
                match binding.get_mut(at) {
                    Some(Some(held)) => {
                        if *held != value {
                            return false;
                        }
                    }
                    Some(slot) => {
                        *slot = Some(value);
                        bound.push(at);
                    }
                    None => return false,
                }
            }
        }
    }
    true
}
