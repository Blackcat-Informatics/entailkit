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
use core::ops::Bound::{Included, Unbounded};

use entailkit_core::{Quantity, bytes_of, map_bytes};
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
    reader.hold(map_bytes::<((Sign, SymbolId), Rows<'_>)>(
        interpretation.tables.len(),
    ))?;
    for (position, table) in interpretation.tables.iter().enumerate() {
        reader.meter.reserve(1)?;
        let position = count(position);
        reader.hold(map_bytes::<&[TermId]>(table.rows.len()))?;
        let mark = reader.mark();
        let operands = signature(reader, position, table.relation)?;
        let rows = tables.entry((table.sign, table.relation)).or_default();
        for (row, entries) in table.rows.iter().enumerate() {
            reader
                .meter
                .reserve(1_u64.saturating_add(entries.len() as u64))?;
            well_formed(reader.theory, position, count(row), &operands, entries)?;
            rows.insert(&**entries);
        }
        reader.rewind(mark);
    }
    premises(reader, &tables)?;
    let theory = reader.theory;
    for (position, rule) in theory.rules().iter().enumerate() {
        reader.meter.reserve(1)?;
        let mark = reader.mark();
        if let Some(law) = Law::read(reader, &tables, count(position), rule)? {
            law.closed(reader)?;
        }
        reader.rewind(mark);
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
                reader.grow(&mut operands)?;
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
        let mark = reader.mark();
        let fact = reader.instance(&claim.content, &[])?;
        if !rows.contains(&*fact.arguments) {
            return Err(Mismatch::Asserted {
                claim: count(position),
            }
            .into());
        }
        reader.rewind(mark);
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
    rows: btree_set::Range<'a, &'a [TermId]>,
    /// Length of the prefix fixed before this premise bound any variables.
    prefix: usize,
    /// The variables the current row of this literal bound.
    bound: Vec<usize>,
}

impl<'a> Frame<'a> {
    /// Seek to the first possible match in the independently checked table.
    /// A free operand ends the prefix even if later operands are fixed.
    fn open(
        pattern: &'a [Operand],
        rows: &'a Rows<'a>,
        binding: &[Option<TermId>],
        meter: &mut dyn Meter,
    ) -> Result<Self, Refusal> {
        // Scan short tables directly. A seek needs a separate key and
        // a tree descent. An unbound leading position cannot narrow it.
        const SCAN_LIMIT: usize = 16;
        let mut key = Vec::new();
        if rows.len() > SCAN_LIMIT
            && pattern
                .first()
                .is_some_and(|&v| fixed(v, binding).is_some())
        {
            // Pay for the key and the boundary probe even if this is
            // the last prefix in the table. Handle order is not semantic.
            meter.reserve(1 + 2 * pattern.len() as u64)?;
            key = Vec::with_capacity(pattern.len());
            for operand in pattern {
                let Some(term) = fixed(*operand, binding) else {
                    break;
                };
                key.push(term);
            }
        }
        Ok(Self {
            rows: rows.range::<[TermId], _>((Included(key.as_slice()), Unbounded)),
            prefix: key.len(),
            pattern,
            bound: Vec::with_capacity(pattern.len()),
        })
    }

    /// All rows with the same prefix are consecutive. Check the boundary
    /// before extending the substitution with any value of this row.
    fn within(&self, row: &[TermId], binding: &[Option<TermId>]) -> bool {
        self.pattern
            .iter()
            .zip(row)
            .take(self.prefix)
            .all(|(&operand, &term)| fixed(operand, binding) == Some(term))
    }
}

fn fixed(operand: Operand, binding: &[Option<TermId>]) -> Option<TermId> {
    match operand {
        Operand::Constant(term) => Some(term),
        Operand::Variable(index) => binding.get(usize::try_from(index).ok()?).copied().flatten(),
    }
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
        let head = crate::head(reader.theory, law, rule)?;
        let Some(holds) = tables.get(&(head.sign, head.relation)) else {
            return Ok(None);
        };
        let width = count(law.variables.len());
        reader.meter.reserve(law.body.len() as u64)?;
        reader.hold(bytes_of::<(Vec<Operand>, &Rows<'_>)>(law.body.len()))?;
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
    fn closed(&self, reader: &mut Reader<'_>) -> Result<(), Refusal> {
        let bound = searching::<Frame<'_>, usize, _>(&self.body);
        let width = self.body.iter().map(|(p, _)| p.len()).max().unwrap_or(0);
        reader.hold(bound + bindings(self.variables, &self.head) + bytes_of::<TermId>(width))?;
        let meter = &mut *reader.meter;
        meter.reserve(self.variables as u64)?;
        let mut binding: Vec<Option<TermId>> = vec![None; self.variables];
        let mut frames: Vec<Frame<'_>> = Vec::with_capacity(self.body.len());
        let mut descend = true;
        loop {
            if descend {
                match self.body.get(frames.len()) {
                    Some((pattern, rows)) => {
                        frames.push(Frame::open(pattern, rows, &binding, meter)?);
                    }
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
            if !frame.within(row, &binding) {
                frames.pop();
                descend = false;
                continue;
            }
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

/// The bytes of one frame `F` for each body literal and one entry `E` for
/// each operand, which the search for the ways a body holds requests.
pub(crate) fn searching<F, E, R>(body: &[(Vec<Operand>, R)]) -> u64 {
    let operands = body.iter().map(|(pattern, _)| pattern.len()).sum();
    bytes_of::<F>(body.len()) + bytes_of::<E>(operands)
}

/// The bytes of the values of the variables of a rule and of one row of its
/// head.
pub(crate) const fn bindings(variables: usize, head: &[Operand]) -> u64 {
    bytes_of::<Option<TermId>>(variables) + bytes_of::<TermId>(head.len())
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
