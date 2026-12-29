// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check of a completed chase.
//!
//! The check reads the termination certificate, the witnesses, the steps
//! and the tables, each once, and then passes over the rules against the
//! tables. It accepts when
//!
//! - the evidence is about the question, or about none when none is asked
//! - the certificate holds for the rules of the theory and names the
//!   snapshot and the selected scopes
//! - each step follows from earlier steps, and each firing creates the
//!   witnesses of its own rule, variables and frontier
//! - the rows and the steps that conclude them correspond one to one, and
//!   each row states the pass its step adds it in
//! - every selected asserted claim is a row of pass zero
//! - every way the body of a rule with no existential variable holds, with
//!   `r` the latest pass it reads, has its head at pass `r` or before
//! - every way the body of an existential rule holds has rows that satisfy
//!   the whole head at pass `r + 1` or before
//! - no rows of the passes before a firing satisfy the whole head.
//!
//! A value of a substitution needs no check of its type. Every variable is
//! in the body, so the value stands in an earlier row at an operand of the
//! type of the variable.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet, btree_map};
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Bound;

use entailkit_core::{Digest, Quantity, bytes_of, gather_bytes, listed, map_bytes};
use entailkit_evidence::{Chase, ChaseFault, ChaseStep, Mismatch, Unsupported, Value, Witness};
use entailkit_ir::{Force, Operand, PreparedTheory, Query, Rule, Sign, SignedAtom};
use entailkit_terms::{SymbolId, TermId};

use crate::interpretation::signature;
use crate::judgment::Finding;
use crate::{Reader, Refusal, count, termination};

/// A relation read with one sign.
pub(crate) type Node = (Sign, SymbolId);

/// What a table states about a row, and whether a step concluded it.
pub(crate) struct Held {
    pass: u32,
    concluded: bool,
    /// The table and the row, as a mismatch names them.
    place: (u32, u32),
}

/// The rows of one signed relation.
pub(crate) type Rows<'a> = BTreeMap<&'a [Value], Held>;

/// The rows of every signed relation that has a table.
pub(crate) type Tables<'a> = BTreeMap<Node, Rows<'a>>;

/// Checks a chase and returns which signs of the question are rows.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    question: &Query,
    chase: &Chase,
) -> Result<Finding, Refusal> {
    let asked = reader.theory.terms().digest(question.goal)?;
    let tables = closed(reader, Some(asked), chase)?;
    let goal = reader.goal(question)?;
    reader.hold(bytes_of::<Value>(goal.len()))?;
    let goal: Vec<Value> = goal.iter().copied().map(Value::Constant).collect();
    let holds = |sign| {
        let rows = tables.get(&(sign, question.relation));
        rows.is_some_and(|rows| rows.contains_key(goal.as_slice()))
    };
    Ok(Finding::Decided {
        supported: holds(Sign::Positive),
        opposed: holds(Sign::Negative),
    })
}

/// Checks a chase about the atom asked about, or about none, and returns
/// its rows.
pub(crate) fn closed<'a>(
    reader: &mut Reader<'_>,
    expected: Option<Digest>,
    chase: &'a Chase,
) -> Result<Tables<'a>, Refusal> {
    let found = chase.question;
    if found != expected {
        return Err(ChaseFault::Question { expected, found }.into());
    }
    termination::check(reader, &chase.certificate)?;
    let laws = laws(reader)?;
    #[cfg(feature = "construction-exercise")]
    let mut structures = created(reader, &laws, chase)?;
    #[cfg(not(feature = "construction-exercise"))]
    witnesses(reader, &laws, &chase.witnesses)?;
    let mut tables = read(reader, chase)?;
    let done = replay(
        reader,
        &laws,
        chase,
        #[cfg(feature = "construction-exercise")]
        &mut structures,
        &mut tables,
    )?;
    founded(reader, &tables)?;
    claims(reader, &tables)?;
    let mark = reader.mark();
    for (rule, law) in (0_u32..).zip(&laws) {
        law.closed(
            reader,
            rule,
            #[cfg(feature = "construction-exercise")]
            &structures,
            &tables,
        )?;
        reader.rewind(mark);
    }
    let firings = done.iter().filter_map(|done| match done {
        Done::Fired(firing) => Some(firing),
        Done::Row(..) => None,
    });
    for firing in firings {
        firing.eligible(
            reader,
            #[cfg(feature = "construction-exercise")]
            &structures,
            &tables,
        )?;
        reader.rewind(mark);
    }
    Ok(tables)
}

/// An atom of a rule: its signed relation and its operands.
pub(crate) struct Atom {
    pub(crate) node: Node,
    operands: Vec<Operand>,
}

impl Atom {
    pub(crate) fn read(
        reader: &mut Reader<'_>,
        atom: &SignedAtom,
        width: u32,
    ) -> Result<Self, Refusal> {
        Ok(Self {
            node: (atom.sign, atom.relation),
            operands: reader.pattern(atom, width)?,
        })
    }

    /// Reads an atom of a head. A triple term that it builds stands as a
    /// variable after those of the rule, and its parts are added to `built`.
    #[cfg(feature = "construction-exercise")]
    fn head(
        reader: &mut Reader<'_>,
        atom: &SignedAtom,
        width: u32,
        built: &mut Vec<[Operand; 3]>,
    ) -> Result<Self, Refusal> {
        Ok(Self {
            node: (atom.sign, atom.relation),
            operands: reader.head(atom, width, built)?,
        })
    }

    /// The row of the atom when each variable has its value.
    fn under(&self, reader: &mut Reader<'_>, values: &[Value]) -> Result<Box<[Value]>, Refusal> {
        self.row(reader, Value::Constant, values)
    }

    /// The row of the atom over values of any kind.
    pub(crate) fn row<V: Copy>(
        &self,
        reader: &mut Reader<'_>,
        constant: fn(TermId) -> V,
        values: &[V],
    ) -> Result<Box<[V]>, Refusal> {
        reader
            .meter
            .reserve(1_u64.saturating_add(self.operands.len() as u64))?;
        let value = |operand: &Operand| match *operand {
            Operand::Constant(term) => Ok(constant(term)),
            Operand::Variable(variable) => {
                let value = usize::try_from(variable).ok().and_then(|at| values.get(at));
                value.copied().ok_or(Mismatch::Foreign)
            }
        };
        reader.hold(bytes_of::<V>(self.operands.len()))?;
        Ok(listed(self.operands.iter().map(value))?.into())
    }
}

/// A rule read for the check.
struct Law {
    identity: Digest,
    /// The number of variables, the universal ones first.
    width: usize,
    universals: usize,
    /// The universal variables that the head uses, ascending.
    frontier: Vec<usize>,
    body: Vec<Atom>,
    head: Vec<Atom>,
    /// The triple terms that the head builds. The head holds each as a
    /// variable after those of the rule.
    #[cfg(feature = "construction-exercise")]
    built: Vec<[Operand; 3]>,
}

/// The triple terms of the theory and of the evidence by their parts.
#[cfg(feature = "construction-exercise")]
struct Structures {
    values: BTreeMap<[Value; 3], Value>,
    /// The parts of each triple term.
    parts: BTreeMap<Value, [Value; 3]>,
    /// Whether a firing built each triple term of the evidence.
    built: Vec<bool>,
}

#[cfg(feature = "construction-exercise")]
impl Structures {
    /// The triple term that a construction builds from the values of the
    /// variables of its rule, or `None` when neither the theory nor the
    /// evidence has it.
    fn value(
        &self,
        reader: &mut Reader<'_>,
        parts: &[Operand; 3],
        known: impl Fn(usize) -> Option<Value>,
    ) -> Result<Option<Value>, Refusal> {
        reader.meter.reserve(4)?;
        let read = |operand: Operand| match operand {
            Operand::Constant(term) => Ok(Value::Constant(term)),
            Operand::Variable(variable) => {
                let value = usize::try_from(variable).ok().and_then(&known);
                value.ok_or(Mismatch::Foreign)
            }
        };
        let [subject, predicate, object] = *parts;
        let parts = [read(subject)?, read(predicate)?, read(object)?];
        Ok(self.values.get(&parts).copied())
    }

    /// Whether a value is a triple term with some parts under a binding. An
    /// existential variable that no row bound gets its value from the part.
    fn unfolds(
        &self,
        reader: &mut Reader<'_>,
        value: Value,
        parts: &[Operand; 3],
        binding: &mut [Option<Value>],
        bound: &mut Vec<usize>,
    ) -> Result<bool, Refusal> {
        reader.meter.reserve(4)?;
        bound.clear();
        let Some(held) = self.parts.get(&value) else {
            return Ok(false);
        };
        Ok(matches(parts, held, binding, bound))
    }
}

/// Reads every rule. A rule whose body does not bind one of its universal
/// variables is not covered.
fn laws(reader: &mut Reader<'_>) -> Result<Vec<Law>, Refusal> {
    let theory = reader.theory;
    reader.hold(bytes_of::<Law>(theory.rules().len()))?;
    let mut laws = Vec::with_capacity(theory.rules().len());
    for (position, rule) in (0_u32..).zip(theory.rules()) {
        reader.meter.reserve(1)?;
        laws.push(law(reader, position, rule)?);
    }
    Ok(laws)
}

fn law(reader: &mut Reader<'_>, position: u32, rule: &Rule) -> Result<Law, Refusal> {
    let width = count(rule.variables.len());
    let mut read = |atoms: &[SignedAtom]| -> Result<Vec<Atom>, Refusal> {
        reader.hold(bytes_of::<Atom>(atoms.len()))?;
        let mut read = Vec::with_capacity(atoms.len());
        for atom in atoms {
            read.push(Atom::read(reader, atom, width)?);
        }
        Ok(read)
    };
    #[cfg(not(feature = "construction-exercise"))]
    let (body, head) = (read(&rule.body)?, read(&rule.head)?);
    #[cfg(feature = "construction-exercise")]
    let body = read(&rule.body)?;
    #[cfg(feature = "construction-exercise")]
    let (head, built) = building(reader, rule, width)?;
    let universals = rule.universals();
    let place = |variable: u32| usize::try_from(variable).ok();
    let listed = place(universals).unwrap_or(usize::MAX);
    reader.hold(bytes_of::<usize>(listed))?;
    let mark = reader.mark();
    let read = body.iter().chain(&head).map(|atom| atom.operands.len());
    reader.hold(gather_bytes::<u32>(read.sum()).saturating_mul(2))?;
    let variables = |atoms: &[Atom]| -> BTreeSet<u32> {
        let operands = atoms.iter().flat_map(|atom| &atom.operands);
        operands
            .filter_map(|operand| match *operand {
                Operand::Constant(_) => None,
                Operand::Variable(variable) => Some(variable),
            })
            .collect()
    };
    let (bound, used) = (variables(&body), variables(&head));
    #[cfg(feature = "construction-exercise")]
    let used = parted(reader, used, &built)?;
    reader.meter.reserve(u64::from(universals))?;
    if let Some(variable) = (0..universals).find(|variable| !bound.contains(variable)) {
        let rule = position;
        return Err(Mismatch::Unsupported(Unsupported::Variable { rule, variable }).into());
    }
    let mut frontier = Vec::with_capacity(listed);
    frontier.extend(used.range(..universals).copied().filter_map(place));
    reader.rewind(mark);
    Ok(Law {
        identity: rule.identity,
        width: rule.variables.len(),
        universals: listed,
        frontier,
        body,
        head,
        #[cfg(feature = "construction-exercise")]
        built,
    })
}

/// Reads the head of a rule with the triple terms that it builds.
#[cfg(feature = "construction-exercise")]
fn building(
    reader: &mut Reader<'_>,
    rule: &Rule,
    width: u32,
) -> Result<(Vec<Atom>, Vec<[Operand; 3]>), Refusal> {
    reader.hold(bytes_of::<Atom>(rule.head.len()))?;
    let (mut head, mut built) = (Vec::with_capacity(rule.head.len()), Vec::new());
    for atom in &rule.head {
        head.push(Atom::head(reader, atom, width, &mut built)?);
    }
    Ok((head, built))
}

/// Adds the variables that some triple terms are made of to those of a head.
#[cfg(feature = "construction-exercise")]
fn parted(
    reader: &mut Reader<'_>,
    mut used: BTreeSet<u32>,
    built: &[[Operand; 3]],
) -> Result<BTreeSet<u32>, Refusal> {
    reader.hold(gather_bytes::<u32>(built.len().saturating_mul(3)).saturating_mul(2))?;
    used.extend(built.iter().flatten().filter_map(|part| match *part {
        Operand::Constant(_) => None,
        Operand::Variable(variable) => Some(variable),
    }));
    Ok(used)
}

/// The entry of a list at a position that evidence names.
pub(crate) fn at<T>(entries: &[T], position: u32) -> Option<&T> {
    usize::try_from(position)
        .ok()
        .and_then(|at| entries.get(at))
}

/// Checks the witnesses as [`witnesses`] does and reads the triple terms.
///
/// The two lists are read together, because a witness can be made for a
/// triple term and a triple term of a witness. A triple term is read once
/// every value it names is, so no value rests on itself.
#[cfg(feature = "construction-exercise")]
fn created(reader: &mut Reader<'_>, laws: &[Law], chase: &Chase) -> Result<Structures, Refusal> {
    let named = reader.theory.structures();
    let number = named.len().saturating_add(chase.quoted.len());
    let entries = (named.len() as u64).saturating_add(chase.quoted.len() as u64);
    reader.meter.reserve(entries.saturating_mul(4))?;
    // The values by their parts and the parts by their value.
    let mapped = map_bytes::<([Value; 3], Value)>(number);
    reader.hold(mapped.saturating_mul(2))?;
    reader.hold(bytes_of::<bool>(chase.quoted.len()))?;
    let named = named.iter().map(|named| {
        (
            named.parts.map(Value::Constant),
            Value::Constant(named.name),
        )
    });
    let mut structures = Structures {
        values: named.clone().collect(),
        parts: named.map(|(parts, name)| (name, parts)).collect(),
        built: Vec::with_capacity(chase.quoted.len()),
    };
    quoted(&mut structures, &chase.quoted, 0)?;
    witnesses(
        reader,
        laws,
        &chase.witnesses,
        &chase.quoted,
        &mut structures,
    )?;
    if structures.built.len() < chase.quoted.len() {
        let quoted = count(structures.built.len());
        return Err(ChaseFault::Part { quoted }.into());
    }
    Ok(structures)
}

/// Reads the next triple terms, up to the first that names a value that is
/// not read. Each is equal to none before it.
#[cfg(feature = "construction-exercise")]
fn quoted(
    structures: &mut Structures,
    listed: &[[Value; 3]],
    witnesses: u32,
) -> Result<(), ChaseFault> {
    while let Some(parts) = listed.get(structures.built.len()) {
        let quoted = count(structures.built.len());
        let earlier = |part: &Value| match *part {
            Value::Constant(_) => true,
            Value::Witness(other) => other < witnesses,
            Value::Quoted(other) => other < quoted,
        };
        if !parts.iter().all(earlier) {
            break;
        }
        if structures
            .values
            .insert(*parts, Value::Quoted(quoted))
            .is_some()
        {
            return Err(ChaseFault::Same { quoted });
        }
        structures.parts.insert(Value::Quoted(quoted), *parts);
        structures.built.push(false);
    }
    Ok(())
}

/// Checks that each witness is of an existential variable of a rule with a
/// frontier of that rule, rests on earlier witnesses, and is not listed
/// before.
fn witnesses(
    reader: &mut Reader<'_>,
    laws: &[Law],
    witnesses: &[Witness],
    #[cfg(feature = "construction-exercise")] triples: &[[Value; 3]],
    #[cfg(feature = "construction-exercise")] structures: &mut Structures,
) -> Result<(), Refusal> {
    let mark = reader.mark();
    reader.hold(map_bytes::<(Digest, u32, &[Value])>(witnesses.len()))?;
    let mut listed = BTreeSet::new();
    for (position, held) in witnesses.iter().enumerate() {
        let entries = 1_u64.saturating_add(held.frontier.len() as u64);
        reader.meter.reserve(entries)?;
        let witness = count(position);
        let law = at(laws, held.rule);
        #[cfg(feature = "construction-exercise")]
        let read = count(structures.built.len());
        let earlier = |value: &Value| match *value {
            Value::Constant(_) => true,
            Value::Witness(other) => other < witness,
            #[cfg(feature = "construction-exercise")]
            Value::Quoted(other) => other < read,
        };
        let fits = |law: &&Law| {
            let variable = usize::try_from(held.variable).unwrap_or(usize::MAX);
            variable < law.width.saturating_sub(law.universals)
                && held.frontier.len() == law.frontier.len()
                && held.frontier.iter().all(earlier)
        };
        let Some(law) = law.filter(fits) else {
            return Err(ChaseFault::Witness { witness }.into());
        };
        if !listed.insert((law.identity, held.variable, &*held.frontier)) {
            return Err(ChaseFault::Twin { witness }.into());
        }
        #[cfg(feature = "construction-exercise")]
        quoted(structures, triples, witness.saturating_add(1))?;
    }
    reader.rewind(mark);
    Ok(())
}

/// Reads the tables. No row is listed twice.
fn read<'a>(reader: &mut Reader<'_>, chase: &'a Chase) -> Result<Tables<'a>, Refusal> {
    reader.hold(map_bytes::<(Node, Rows<'_>)>(chase.tables.len()))?;
    let mut tables = Tables::new();
    for (position, table) in chase.tables.iter().enumerate() {
        reader.meter.reserve(1)?;
        let position = count(position);
        let mark = reader.mark();
        signature(reader, position, table.relation)?;
        reader.rewind(mark);
        reader.hold(map_bytes::<(&[Value], Held)>(table.rows.len()))?;
        let rows = tables.entry((table.sign, table.relation)).or_default();
        for (row, entries) in table.rows.iter().enumerate() {
            let length = entries.values.len() as u64;
            reader.meter.reserve(1_u64.saturating_add(length))?;
            let place = (position, count(row));
            let held = Held {
                pass: entries.pass,
                concluded: false,
                place,
            };
            if rows.insert(&entries.values, held).is_some() {
                let (table, row) = place;
                return Err(Mismatch::Repeated { table, row }.into());
            }
        }
    }
    Ok(tables)
}

/// What a step obtained: a row or a firing, and its pass.
enum Done<'a> {
    Row(Node, Box<[Value]>, u32),
    Fired(Firing<'a>),
}

impl Done<'_> {
    const fn pass(&self) -> u32 {
        match self {
            Self::Row(_, _, pass) => *pass,
            Self::Fired(firing) => firing.pass,
        }
    }
}

/// A checked firing.
struct Firing<'a> {
    step: u32,
    law: &'a Law,
    /// The value of every variable of the rule, the witnesses last. The
    /// triple terms that the head builds follow them.
    values: Vec<Value>,
    pass: u32,
}

/// Checks every step and that each row it concludes is a row of the tables
/// with the pass of the step, concluded once. Returns what each obtained.
#[expect(
    clippy::too_many_lines,
    reason = "the lint counts the lines that only the construction exercise builds"
)]
fn replay<'a>(
    reader: &mut Reader<'_>,
    laws: &'a [Law],
    chase: &Chase,
    #[cfg(feature = "construction-exercise")] structures: &mut Structures,
    tables: &mut Tables<'_>,
) -> Result<Vec<Done<'a>>, Refusal> {
    let listed = bytes_of::<Done<'_>>(chase.steps.len());
    reader.hold(listed.saturating_add(bytes_of::<bool>(chase.witnesses.len())))?;
    let mut done: Vec<Done<'a>> = Vec::with_capacity(chase.steps.len());
    let mut created = vec![false; chase.witnesses.len()];
    for (index, step) in chase.steps.iter().enumerate() {
        reader.meter.reserve(1)?;
        let position = u32::try_from(index).map_err(|_overflow| Mismatch::Length)?;
        let next = match step {
            ChaseStep::Claim(claim) => {
                let mark = reader.mark();
                let ground = crate::derivation::premise(reader, position, *claim)?;
                // The values stay and the terms are dropped.
                let boxed = bytes_of::<Value>(ground.arguments.len());
                reader.hold(boxed)?;
                reader.rewind(mark.saturating_add(boxed));
                let values = ground.arguments.iter().copied().map(Value::Constant);
                Done::Row((ground.sign, ground.relation), values.collect(), 0)
            }
            ChaseStep::Rule {
                rule,
                substitution,
                premises,
            } => {
                let law = applied(reader, position, laws, *rule, substitution)?;
                let [head] = &*law.head else {
                    return Err(ChaseFault::Kind { step: position }.into());
                };
                if law.width != law.universals {
                    return Err(ChaseFault::Kind { step: position }.into());
                }
                #[cfg(feature = "construction-exercise")]
                if !law.built.is_empty() {
                    return Err(ChaseFault::Kind { step: position }.into());
                }
                let pass = matched(reader, position, law, substitution, premises, &done)?;
                let row = head.under(reader, substitution)?;
                Done::Row(head.node, row, pass)
            }
            ChaseStep::Trigger {
                rule,
                substitution,
                witnesses,
                premises,
            } => {
                let law = applied(reader, position, laws, *rule, substitution)?;
                #[cfg(feature = "construction-exercise")]
                if law.width == law.universals && law.built.is_empty() {
                    return Err(ChaseFault::Kind { step: position }.into());
                }
                #[cfg(not(feature = "construction-exercise"))]
                if law.width == law.universals {
                    return Err(ChaseFault::Kind { step: position }.into());
                }
                let pass = matched(reader, position, law, substitution, premises, &done)?;
                reader.hold(bytes_of::<Value>(law.width))?;
                let mut values = Vec::with_capacity(law.width);
                values.extend_from_slice(substitution);
                let mut firing = Firing {
                    step: position,
                    law,
                    values,
                    pass: pass.saturating_add(1),
                };
                firing.creates(reader, *rule, witnesses, chase, &mut created)?;
                #[cfg(feature = "construction-exercise")]
                firing.builds(reader, structures)?;
                Done::Fired(firing)
            }
            ChaseStep::Head { trigger, atom } => {
                let missing = ChaseFault::Atom { step: position };
                let Some(Done::Fired(firing)) = at(&done, *trigger) else {
                    return Err(missing.into());
                };
                let head = at(&firing.law.head, *atom).ok_or(missing)?;
                let row = head.under(reader, &firing.values)?;
                Done::Row(head.node, row, firing.pass)
            }
        };
        if let Done::Row(node, values, pass) = &next {
            conclude(tables, position, *node, values, *pass)?;
        }
        done.push(next);
    }
    if let Some(orphan) = created.iter().position(|&created| !created) {
        let witness = count(orphan);
        return Err(ChaseFault::Orphan { witness }.into());
    }
    #[cfg(feature = "construction-exercise")]
    if let Some(unbuilt) = structures.built.iter().position(|&built| !built) {
        let quoted = count(unbuilt);
        return Err(ChaseFault::Unbuilt { quoted }.into());
    }
    Ok(done)
}

/// The rule a step applies, when the substitution has a value for each of
/// its universal variables.
fn applied<'a>(
    reader: &mut Reader<'_>,
    step: u32,
    laws: &'a [Law],
    rule: u32,
    substitution: &[Value],
) -> Result<&'a Law, Refusal> {
    reader.meter.reserve(substitution.len() as u64)?;
    let law = at(laws, rule).ok_or(Mismatch::Rule { step })?;
    if substitution.len() != law.universals {
        return Err(Mismatch::Substitution {
            step,
            expected: count(law.universals),
            found: count(substitution.len()),
        }
        .into());
    }
    Ok(law)
}

/// Checks that each premise of a step is an earlier one that concludes its
/// body literal, and returns the latest pass of the premises.
fn matched(
    reader: &mut Reader<'_>,
    step: u32,
    law: &Law,
    substitution: &[Value],
    premises: &[u32],
    done: &[Done<'_>],
) -> Result<u32, Refusal> {
    if premises.len() != law.body.len() {
        return Err(Mismatch::Ports {
            step,
            expected: count(law.body.len()),
            found: count(premises.len()),
        }
        .into());
    }
    let mut latest = 0;
    for ((port, &premise), literal) in (0_u32..).zip(premises).zip(&law.body) {
        let earlier = at(done, premise).ok_or(Mismatch::Order { step, port })?;
        let mark = reader.mark();
        let row = literal.under(reader, substitution)?;
        let concludes = match earlier {
            Done::Row(node, values, _) => *node == literal.node && *values == row,
            Done::Fired(_) => false,
        };
        if !concludes {
            return Err(Mismatch::Premise { step, port }.into());
        }
        drop(row);
        reader.rewind(mark);
        latest = earlier.pass().max(latest);
    }
    Ok(latest)
}

/// Marks the row that a step concludes.
fn conclude(
    tables: &mut Tables<'_>,
    step: u32,
    node: Node,
    values: &[Value],
    pass: u32,
) -> Result<(), ChaseFault> {
    let rows = tables.get_mut(&node);
    let held = rows.and_then(|rows| rows.get_mut(values));
    let held = held.ok_or(ChaseFault::Unlisted { step })?;
    if held.concluded {
        return Err(ChaseFault::Again { step });
    }
    if held.pass != pass {
        return Err(ChaseFault::Pass { step });
    }
    held.concluded = true;
    Ok(())
}

/// Checks that a step concludes every row.
fn founded(reader: &mut Reader<'_>, tables: &Tables<'_>) -> Result<(), Refusal> {
    for rows in tables.values() {
        reader.meter.reserve(rows.len() as u64)?;
        let open = rows.values().find(|held| !held.concluded);
        if let Some(&Held {
            place: (table, row),
            ..
        }) = open
        {
            return Err(Mismatch::Unfounded { table, row }.into());
        }
    }
    Ok(())
}

/// Checks that every selected asserted claim is a row of pass zero.
fn claims(reader: &mut Reader<'_>, tables: &Tables<'_>) -> Result<(), Refusal> {
    let theory: &PreparedTheory = reader.theory;
    for (position, claim) in (0_u32..).zip(theory.claims()) {
        reader.meter.reserve(1)?;
        if claim.force != Force::Asserted || !reader.scopes.contains(&claim.scope) {
            continue;
        }
        let mark = reader.mark();
        let fact = reader.instance(&claim.content, &[])?;
        reader.hold(bytes_of::<Value>(fact.arguments.len()))?;
        let values: Vec<Value> = fact
            .arguments
            .iter()
            .copied()
            .map(Value::Constant)
            .collect();
        let rows = tables.get(&(fact.sign, fact.relation));
        let held = rows.and_then(|rows| rows.get(values.as_slice()));
        if held.is_none_or(|held| held.pass != 0) {
            return Err(Mismatch::Asserted { claim: position }.into());
        }
        reader.rewind(mark);
    }
    Ok(())
}

impl Firing<'_> {
    /// Adds the witnesses a firing creates to its values. Each is of its
    /// rule, its variable and its frontier, and no earlier firing created
    /// it.
    fn creates(
        &mut self,
        reader: &mut Reader<'_>,
        rule: u32,
        witnesses: &[u32],
        chase: &Chase,
        created: &mut [bool],
    ) -> Result<(), Refusal> {
        let fault = ChaseFault::Created { step: self.step };
        let mark = reader.mark();
        reader.hold(bytes_of::<Value>(self.law.frontier.len()))?;
        let mut frontier: Vec<Value> = Vec::with_capacity(self.law.frontier.len());
        let used = self.law.frontier.iter();
        frontier.extend(used.filter_map(|&at| self.values.get(at).copied()));
        if witnesses.len() != self.law.width.saturating_sub(self.law.universals) {
            return Err(fault.into());
        }
        for (variable, &witness) in (0_u32..).zip(witnesses) {
            reader
                .meter
                .reserve(1_u64.saturating_add(frontier.len() as u64))?;
            let held = at(&chase.witnesses, witness).ok_or(fault)?;
            let own = held.rule == rule && held.variable == variable && *held.frontier == *frontier;
            let place = usize::try_from(witness).ok();
            let flag = place.and_then(|at| created.get_mut(at)).ok_or(fault)?;
            if !own || *flag {
                return Err(fault.into());
            }
            *flag = true;
            self.values.push(Value::Witness(witness));
        }
        reader.rewind(mark);
        Ok(())
    }

    /// Adds the triple terms that the head builds to the values of a firing.
    /// Each is one that the theory names or that the evidence lists.
    #[cfg(feature = "construction-exercise")]
    fn builds(
        &mut self,
        reader: &mut Reader<'_>,
        structures: &mut Structures,
    ) -> Result<(), Refusal> {
        reader.hold(bytes_of::<Value>(self.law.built.len()))?;
        self.values.reserve_exact(self.law.built.len());
        for parts in &self.law.built {
            let known = |at: usize| self.values.get(at).copied();
            let value = structures.value(reader, parts, known)?;
            let step = self.step;
            let value = value.ok_or(ChaseFault::Unnamed { step })?;
            if let Value::Quoted(quoted) = value {
                let place = usize::try_from(quoted).ok();
                if let Some(built) = place.and_then(|at| structures.built.get_mut(at)) {
                    *built = true;
                }
            }
            self.values.push(value);
        }
        Ok(())
    }

    /// Checks that every head atom of a firing is a row by its pass, and
    /// that no rows of the passes before satisfy the whole head.
    fn eligible(
        &self,
        reader: &mut Reader<'_>,
        #[cfg(feature = "construction-exercise")] structures: &Structures,
        tables: &Tables<'_>,
    ) -> Result<(), Refusal> {
        let step = self.step;
        for atom in &self.law.head {
            let mark = reader.mark();
            let row = atom.under(reader, &self.values)?;
            let held = tables.get(&atom.node).and_then(|rows| rows.get(&*row));
            if held.is_none_or(|held| held.pass > self.pass) {
                return Err(ChaseFault::Unlisted { step }.into());
            }
            drop(row);
            reader.rewind(mark);
        }
        let known = self.values.iter().take(self.law.universals).copied();
        let searched = bytes_of::<Option<Value>>(self.law.width);
        reader.hold(searched.saturating_add(Ways::memory(&self.law.head)))?;
        let mut binding: Vec<Option<Value>> = Vec::with_capacity(self.law.width);
        binding.extend(known.map(Some));
        let before = self.pass.saturating_sub(1);
        if self.law.satisfied(
            reader,
            &mut binding,
            before,
            #[cfg(feature = "construction-exercise")]
            structures,
            tables,
        )? {
            return Err(ChaseFault::Satisfied { step }.into());
        }
        Ok(())
    }
}

impl Law {
    /// Whether rows up to a pass satisfy the whole head under some values
    /// of its existential variables. The binding has the universal ones.
    fn satisfied(
        &self,
        reader: &mut Reader<'_>,
        binding: &mut Vec<Option<Value>>,
        limit: u32,
        #[cfg(feature = "construction-exercise")] structures: &Structures,
        tables: &Tables<'_>,
    ) -> Result<bool, Refusal> {
        binding.truncate(self.universals);
        binding.resize(self.width, None);
        #[cfg(feature = "construction-exercise")]
        if !self.built.is_empty() {
            return self.built_satisfied(reader, binding, limit, structures, tables);
        }
        let mut ways = Ways::open(&self.head, tables, limit);
        Ok(ways.next(reader, binding)?.is_some())
    }

    /// Whether rows up to a pass satisfy a head that builds triple terms.
    ///
    /// A triple term of known parts has one value. It is in no row when
    /// neither the theory nor the evidence has it. One with a part that is an
    /// existential variable is read from a row and compared by its parts.
    #[cfg(feature = "construction-exercise")]
    fn built_satisfied(
        &self,
        reader: &mut Reader<'_>,
        binding: &mut Vec<Option<Value>>,
        limit: u32,
        structures: &Structures,
        tables: &Tables<'_>,
    ) -> Result<bool, Refusal> {
        reader.hold(bytes_of::<Option<Value>>(self.built.len()))?;
        binding.reserve_exact(self.built.len());
        let mut open = Vec::new();
        for (place, parts) in (self.width..).zip(&self.built) {
            let created = parts.iter().any(|part| match *part {
                Operand::Constant(_) => false,
                Operand::Variable(at) => at >= count(self.universals),
            });
            if created {
                reader.grow(&mut open)?;
                open.push((place, parts));
                binding.push(None);
                continue;
            }
            let known = |at: usize| binding.get(at).copied().flatten();
            let Some(value) = structures.value(reader, parts, known)? else {
                return Ok(false);
            };
            binding.push(Some(value));
        }
        let mut ways = Ways::open(&self.head, tables, limit);
        // The values of a way are copied, because the ways go on from them.
        let copied = bytes_of::<Option<Value>>(binding.len());
        reader.hold(copied.saturating_add(bytes_of::<[usize; 3]>(1)))?;
        let mut tried = Vec::with_capacity(binding.len());
        let mut bound = Vec::with_capacity(3);
        'ways: while ways.next(reader, binding)?.is_some() {
            tried.clone_from(binding);
            for &(place, parts) in &open {
                let value = tried.get(place).copied().flatten();
                let value = value.ok_or(Mismatch::Foreign)?;
                if !structures.unfolds(reader, value, parts, &mut tried, &mut bound)? {
                    continue 'ways;
                }
            }
            return Ok(true);
        }
        Ok(false)
    }

    /// Checks the head for every way the body holds.
    fn closed(
        &self,
        reader: &mut Reader<'_>,
        rule: u32,
        #[cfg(feature = "construction-exercise")] structures: &Structures,
        tables: &Tables<'_>,
    ) -> Result<(), Refusal> {
        reader.meter.reserve(self.width as u64)?;
        // The binding of the body, that of the head and the values of a way.
        let bound = bytes_of::<Option<Value>>(self.width).saturating_mul(3);
        let ways = Ways::memory(&self.body).saturating_add(Ways::memory(&self.head));
        reader.hold(bound.saturating_add(ways))?;
        let mut binding = vec![None; self.width];
        let mut ways = Ways::open(&self.body, tables, u32::MAX);
        while let Some(latest) = ways.next(reader, &mut binding)? {
            #[cfg(feature = "construction-exercise")]
            if !self.built.is_empty() {
                reader.meter.reserve(self.width as u64)?;
                let (mut known, mark) = (binding.clone(), reader.mark());
                let next = latest.saturating_add(1);
                if !self.satisfied(reader, &mut known, next, structures, tables)? {
                    return Err(ChaseFault::Active { rule }.into());
                }
                drop(known);
                reader.rewind(mark);
                continue;
            }
            if self.width > self.universals {
                reader.meter.reserve(self.width as u64)?;
                let mut known = binding.clone();
                let next = latest.saturating_add(1);
                if !self.satisfied(
                    reader,
                    &mut known,
                    next,
                    #[cfg(feature = "construction-exercise")]
                    structures,
                    tables,
                )? {
                    return Err(ChaseFault::Active { rule }.into());
                }
                continue;
            }
            let mut values: Vec<Value> = Vec::with_capacity(self.width);
            values.extend(binding.iter().copied().flatten());
            for head in &self.head {
                let mark = reader.mark();
                let row = head.under(reader, &values)?;
                let held = tables.get(&head.node).and_then(|rows| rows.get(&*row));
                if held.is_none_or(|held| held.pass > latest) {
                    return Err(Mismatch::Law { rule }.into());
                }
                drop(row);
                reader.rewind(mark);
            }
        }
        Ok(())
    }
}

/// One atom during the enumeration of the ways some atoms hold.
struct Frame<'a> {
    operands: &'a [Operand],
    /// The values of the leading operands that are known before a row is
    /// read. The rows that begin with them are consecutive.
    prefix: Vec<Value>,
    rows: btree_map::Range<'a, &'a [Value], Held>,
    /// The variables the current row bound.
    bound: Vec<usize>,
    /// The latest pass among the current rows of this atom and those
    /// before it.
    latest: u32,
}

/// The ways some atoms hold together in the rows up to a pass, one at a
/// time.
struct Ways<'a> {
    atoms: &'a [Atom],
    tables: &'a Tables<'a>,
    limit: u32,
    frames: Vec<Frame<'a>>,
    begun: bool,
}

impl<'a> Ways<'a> {
    /// The bytes that the ways of some atoms request.
    fn memory(atoms: &[Atom]) -> u64 {
        let known = atoms.iter().map(|atom| atom.operands.len()).sum();
        let frames = bytes_of::<Frame<'_>>(atoms.len());
        frames.saturating_add(bytes_of::<(Value, usize)>(known))
    }

    fn open(atoms: &'a [Atom], tables: &'a Tables<'a>, limit: u32) -> Self {
        Self {
            atoms,
            tables,
            limit,
            frames: Vec::with_capacity(atoms.len()),
            begun: false,
        }
    }

    /// Moves to the next way, leaves its values in the binding and returns
    /// the latest pass it reads. Returns `None` after the last one. The
    /// binding of the first call has the values that are given, and each
    /// later call takes the binding the call before it left.
    ///
    /// An atom that is opened costs a step and one for each operand, and a
    /// row that is read costs the same.
    fn next(
        &mut self,
        reader: &mut Reader<'_>,
        binding: &mut [Option<Value>],
    ) -> Result<Option<u32>, Refusal> {
        let mut descend = !self.begun;
        self.begun = true;
        loop {
            if descend {
                let latest = self.frames.last().map_or(0, |frame| frame.latest);
                let Some(atom) = self.atoms.get(self.frames.len()) else {
                    return Ok(Some(latest));
                };
                reader
                    .meter
                    .reserve(1_u64.saturating_add(atom.operands.len() as u64))?;
                let Some(rows) = self.tables.get(&atom.node) else {
                    descend = false;
                    if self.frames.is_empty() {
                        return Ok(None);
                    }
                    continue;
                };
                self.frames.push(Frame::open(&atom.operands, rows, binding));
            }
            let before = self.frames.len().checked_sub(2);
            let before = before.and_then(|at| self.frames.get(at));
            let before = before.map_or(0, |frame| frame.latest);
            let Some(frame) = self.frames.last_mut() else {
                return Ok(None);
            };
            for variable in frame.bound.drain(..) {
                if let Some(slot) = binding.get_mut(variable) {
                    *slot = None;
                }
            }
            let next = frame.rows.next();
            let next = next.filter(|(row, _)| row.starts_with(&frame.prefix));
            let Some((row, held)) = next else {
                self.frames.pop();
                descend = false;
                continue;
            };
            reader
                .meter
                .reserve(1_u64.saturating_add(row.len() as u64))?;
            reader.meter.hold(Quantity::Joins, 1)?;
            frame.latest = held.pass.max(before);
            descend =
                held.pass <= self.limit && matches(frame.operands, row, binding, &mut frame.bound);
        }
    }
}

impl<'a> Frame<'a> {
    /// Opens an atom at the first row that agrees with the values its
    /// leading operands have.
    fn open(operands: &'a [Operand], rows: &'a Rows<'a>, binding: &[Option<Value>]) -> Self {
        let known = |operand: &Operand| match *operand {
            Operand::Constant(term) => Some(Value::Constant(term)),
            Operand::Variable(variable) => {
                let place = usize::try_from(variable).ok();
                place.and_then(|at| binding.get(at)).copied().flatten()
            }
        };
        let mut prefix: Vec<Value> = Vec::with_capacity(operands.len());
        prefix.extend(operands.iter().map_while(known));
        let from = Bound::Included(prefix.as_slice());
        let rows = rows.range::<[Value], _>((from, Bound::Unbounded));
        Self {
            operands,
            prefix,
            rows,
            bound: Vec::with_capacity(operands.len()),
            latest: 0,
        }
    }
}

/// Extends a binding so that an atom reads as a row, and records the
/// variables it binds. Returns whether the atom can read as the row. Every
/// row of a relation has its arity, because a step concluded it.
fn matches(
    operands: &[Operand],
    row: &[Value],
    binding: &mut [Option<Value>],
    bound: &mut Vec<usize>,
) -> bool {
    for (operand, &value) in operands.iter().zip(row) {
        let variable = match *operand {
            Operand::Constant(term) if value == Value::Constant(term) => continue,
            Operand::Constant(_) => return false,
            Operand::Variable(variable) => variable,
        };
        let place = usize::try_from(variable).ok();
        let Some((at, slot)) = place.and_then(|at| Some((at, binding.get_mut(at)?))) else {
            return false;
        };
        match *slot {
            Some(held) if held == value => {}
            Some(_) => return false,
            None => {
                *slot = Some(value);
                bound.push(at);
            }
        }
    }
    true
}
