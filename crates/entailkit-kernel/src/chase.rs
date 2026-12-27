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

use entailkit_core::{Digest, Quantity};
use entailkit_evidence::{
    Chase, ChaseFault, ChaseStep, Meter, Mismatch, Unsupported, Value, Witness,
};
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
    witnesses(reader, &laws, &chase.witnesses)?;
    let mut tables = read(reader, chase)?;
    let firings = replay(reader, &laws, chase, &mut tables)?;
    founded(reader, &tables)?;
    claims(reader, &tables)?;
    for (rule, law) in (0_u32..).zip(&laws) {
        law.closed(reader.meter, rule, &tables)?;
    }
    for firing in &firings {
        firing.eligible(reader.meter, &tables)?;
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

    /// The row of the atom when each variable has its value.
    fn under(&self, meter: &mut dyn Meter, values: &[Value]) -> Result<Box<[Value]>, Refusal> {
        self.row(meter, Value::Constant, values)
    }

    /// The row of the atom over values of any kind.
    pub(crate) fn row<V: Copy>(
        &self,
        meter: &mut dyn Meter,
        constant: fn(TermId) -> V,
        values: &[V],
    ) -> Result<Box<[V]>, Refusal> {
        meter.reserve(1_u64.saturating_add(self.operands.len() as u64))?;
        let value = |operand: &Operand| match *operand {
            Operand::Constant(term) => Ok(constant(term)),
            Operand::Variable(variable) => {
                let value = usize::try_from(variable).ok().and_then(|at| values.get(at));
                value.copied().ok_or(Mismatch::Foreign.into())
            }
        };
        self.operands.iter().map(value).collect()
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
}

/// Reads every rule. A rule whose body does not bind one of its universal
/// variables is not covered.
fn laws(reader: &mut Reader<'_>) -> Result<Vec<Law>, Refusal> {
    let theory = reader.theory;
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
        atoms
            .iter()
            .map(|atom| Atom::read(reader, atom, width))
            .collect()
    };
    let (body, head) = (read(&rule.body)?, read(&rule.head)?);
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
    let universals = rule.universals();
    reader.meter.reserve(u64::from(universals))?;
    if let Some(variable) = (0..universals).find(|variable| !bound.contains(variable)) {
        let rule = position;
        return Err(Mismatch::Unsupported(Unsupported::Variable { rule, variable }).into());
    }
    let place = |variable: u32| usize::try_from(variable).ok();
    let frontier = used.range(..universals).copied().filter_map(place);
    Ok(Law {
        identity: rule.identity,
        width: rule.variables.len(),
        universals: place(universals).unwrap_or(usize::MAX),
        frontier: frontier.collect(),
        body,
        head,
    })
}

/// The entry of a list at a position that evidence names.
pub(crate) fn at<T>(entries: &[T], position: u32) -> Option<&T> {
    usize::try_from(position)
        .ok()
        .and_then(|at| entries.get(at))
}

/// Checks that each witness is of an existential variable of a rule with a
/// frontier of that rule, rests on earlier witnesses, and is not listed
/// before.
fn witnesses(reader: &mut Reader<'_>, laws: &[Law], witnesses: &[Witness]) -> Result<(), Refusal> {
    let mut listed = BTreeSet::new();
    for (position, held) in witnesses.iter().enumerate() {
        let entries = 1_u64.saturating_add(held.frontier.len() as u64);
        reader.meter.reserve(entries)?;
        let witness = count(position);
        let law = at(laws, held.rule);
        let earlier = |value: &Value| match *value {
            Value::Constant(_) => true,
            Value::Witness(other) => other < witness,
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
    }
    Ok(())
}

/// Reads the tables. No row is listed twice.
fn read<'a>(reader: &mut Reader<'_>, chase: &'a Chase) -> Result<Tables<'a>, Refusal> {
    let mut tables = Tables::new();
    for (position, table) in chase.tables.iter().enumerate() {
        reader.meter.reserve(1)?;
        let position = count(position);
        signature(reader, position, table.relation)?;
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
    /// The value of every variable of the rule, the witnesses last.
    values: Vec<Value>,
    pass: u32,
}

/// Checks every step and that each row it concludes is a row of the tables
/// with the pass of the step, concluded once. Returns the firings.
fn replay<'a>(
    reader: &mut Reader<'_>,
    laws: &'a [Law],
    chase: &Chase,
    tables: &mut Tables<'_>,
) -> Result<Vec<Firing<'a>>, Refusal> {
    let mut done: Vec<Done<'a>> = Vec::new();
    let mut created = vec![false; chase.witnesses.len()];
    for (index, step) in chase.steps.iter().enumerate() {
        reader.meter.reserve(1)?;
        let position = u32::try_from(index).map_err(|_overflow| Mismatch::Length)?;
        let next = match step {
            ChaseStep::Claim(claim) => {
                let ground = crate::derivation::premise(reader, position, *claim)?;
                let values = ground.arguments.iter().copied().map(Value::Constant);
                Done::Row((ground.sign, ground.relation), values.collect(), 0)
            }
            ChaseStep::Rule {
                rule,
                substitution,
                premises,
            } => {
                let law = applied(reader.meter, position, laws, *rule, substitution)?;
                let [head] = &*law.head else {
                    return Err(ChaseFault::Kind { step: position }.into());
                };
                if law.width != law.universals {
                    return Err(ChaseFault::Kind { step: position }.into());
                }
                let pass = matched(reader.meter, position, law, substitution, premises, &done)?;
                let row = head.under(reader.meter, substitution)?;
                Done::Row(head.node, row, pass)
            }
            ChaseStep::Trigger {
                rule,
                substitution,
                witnesses,
                premises,
            } => {
                let law = applied(reader.meter, position, laws, *rule, substitution)?;
                if law.width == law.universals {
                    return Err(ChaseFault::Kind { step: position }.into());
                }
                let pass = matched(reader.meter, position, law, substitution, premises, &done)?;
                let mut firing = Firing {
                    step: position,
                    law,
                    values: substitution.to_vec(),
                    pass: pass.saturating_add(1),
                };
                firing.creates(reader, *rule, witnesses, chase, &mut created)?;
                Done::Fired(firing)
            }
            ChaseStep::Head { trigger, atom } => {
                let missing = ChaseFault::Atom { step: position };
                let Some(Done::Fired(firing)) = at(&done, *trigger) else {
                    return Err(missing.into());
                };
                let head = at(&firing.law.head, *atom).ok_or(missing)?;
                let row = head.under(reader.meter, &firing.values)?;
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
    let firings = done.into_iter().filter_map(|done| match done {
        Done::Fired(firing) => Some(firing),
        Done::Row(..) => None,
    });
    Ok(firings.collect())
}

/// The rule a step applies, when the substitution has a value for each of
/// its universal variables.
fn applied<'a>(
    meter: &mut dyn Meter,
    step: u32,
    laws: &'a [Law],
    rule: u32,
    substitution: &[Value],
) -> Result<&'a Law, Refusal> {
    meter.reserve(substitution.len() as u64)?;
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
    meter: &mut dyn Meter,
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
        let row = literal.under(meter, substitution)?;
        let concludes = match earlier {
            Done::Row(node, values, _) => *node == literal.node && *values == row,
            Done::Fired(_) => false,
        };
        if !concludes {
            return Err(Mismatch::Premise { step, port }.into());
        }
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
        let fact = reader.instance(&claim.content, &[])?;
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
        let frontier = self.law.frontier.iter();
        let frontier: Vec<Value> = frontier
            .filter_map(|&at| self.values.get(at).copied())
            .collect();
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
        Ok(())
    }

    /// Checks that every head atom of a firing is a row by its pass, and
    /// that no rows of the passes before satisfy the whole head.
    fn eligible(&self, meter: &mut dyn Meter, tables: &Tables<'_>) -> Result<(), Refusal> {
        let step = self.step;
        for atom in &self.law.head {
            let row = atom.under(meter, &self.values)?;
            let held = tables.get(&atom.node).and_then(|rows| rows.get(&*row));
            if held.is_none_or(|held| held.pass > self.pass) {
                return Err(ChaseFault::Unlisted { step }.into());
            }
        }
        let known = self.values.iter().take(self.law.universals).copied();
        let mut binding: Vec<Option<Value>> = known.map(Some).collect();
        let before = self.pass.saturating_sub(1);
        if self.law.satisfied(meter, &mut binding, before, tables)? {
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
        meter: &mut dyn Meter,
        binding: &mut Vec<Option<Value>>,
        limit: u32,
        tables: &Tables<'_>,
    ) -> Result<bool, Refusal> {
        binding.truncate(self.universals);
        binding.resize(self.width, None);
        let mut ways = Ways::open(&self.head, tables, limit);
        Ok(ways.next(meter, binding)?.is_some())
    }

    /// Checks the head for every way the body holds.
    fn closed(&self, meter: &mut dyn Meter, rule: u32, tables: &Tables<'_>) -> Result<(), Refusal> {
        meter.reserve(self.width as u64)?;
        let mut binding = vec![None; self.width];
        let mut ways = Ways::open(&self.body, tables, u32::MAX);
        while let Some(latest) = ways.next(meter, &mut binding)? {
            if self.width > self.universals {
                meter.reserve(self.width as u64)?;
                let mut known = binding.clone();
                let next = latest.saturating_add(1);
                if !self.satisfied(meter, &mut known, next, tables)? {
                    return Err(ChaseFault::Active { rule }.into());
                }
                continue;
            }
            let values: Vec<Value> = binding.iter().copied().flatten().collect();
            for head in &self.head {
                let row = head.under(meter, &values)?;
                let held = tables.get(&head.node).and_then(|rows| rows.get(&*row));
                if held.is_none_or(|held| held.pass > latest) {
                    return Err(Mismatch::Law { rule }.into());
                }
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
    const fn open(atoms: &'a [Atom], tables: &'a Tables<'a>, limit: u32) -> Self {
        Self {
            atoms,
            tables,
            limit,
            frames: Vec::new(),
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
        meter: &mut dyn Meter,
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
                meter.reserve(1_u64.saturating_add(atom.operands.len() as u64))?;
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
            meter.reserve(1_u64.saturating_add(row.len() as u64))?;
            meter.hold(Quantity::Joins, 1)?;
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
        let prefix: Vec<Value> = operands.iter().map_while(known).collect();
        let from = Bound::Included(prefix.as_slice());
        let rows = rows.range::<[Value], _>((from, Bound::Unbounded));
        Self {
            operands,
            prefix,
            rows,
            bound: Vec::new(),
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
