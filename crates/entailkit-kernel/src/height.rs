// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The check that a derivation is of least height.
//!
//! The derivation is checked before and gives the height to compare with.
//! The levels of an explanation bound from below the height of every
//! literal the question depends on, once they are closed: every selected
//! asserted claim is at level zero, and a rule whose body holds in the
//! levels up to `h` has its head at level `h + 1` or lower. The check reads
//! each way a rule body holds in the levels once. It finds the relations
//! the question depends on from the rules of the theory, so evidence that
//! leaves one out is refused at the first claim or rule about it.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet, btree_map};
use alloc::vec;
use alloc::vec::Vec;
use core::ops::Bound;

use entailkit_core::{Quantity, bytes_of, lists_bytes, map_bytes};
use entailkit_evidence::{Explanation, Meter, Mismatch, Step, Table};
use entailkit_ir::{Force, Operand, Query, Rule, Sign};
use entailkit_terms::{SymbolId, TermId};

use crate::interpretation::{bindings, matches, searching, signature, value, well_formed};
use crate::{Ground, Reader, Refusal, count};

/// A relation read with one sign.
type Node = (Sign, SymbolId);

/// The rows of one signed relation, each with its level.
type Rows<'a> = BTreeMap<&'a [TermId], u32>;

/// The rows of every signed relation that some level holds.
type Levels<'a> = BTreeMap<Node, Rows<'a>>;

/// The rules that conclude each signed relation the question depends on,
/// each with its position.
type Cone<'a> = BTreeMap<Node, Vec<(u32, &'a Rule)>>;

/// Checks that no derivation of the question with `sign` is lower than the
/// derivation of the explanation, and returns the height of that one. The
/// derivation concludes the question with `sign`, which the caller checked.
pub(crate) fn check(
    reader: &mut Reader<'_>,
    question: &Query,
    sign: Sign,
    explanation: &Explanation,
) -> Result<u32, Refusal> {
    let height = height(reader, explanation)?;
    let (expected, found) = (height.saturating_sub(1), count(explanation.levels.len()));
    if found != expected {
        return Err(Mismatch::Levels { expected, found }.into());
    }
    if height == 0 {
        return Ok(height);
    }
    let goal = Ground {
        sign,
        relation: question.relation,
        arguments: reader.goal(question)?,
    };
    let levels = read(reader, &explanation.levels)?;
    let cone = cone(reader, (sign, question.relation))?;
    premises(reader, &cone, &levels, expected, &goal)?;
    // No literal of a rule body holds when there is no level.
    if expected > 0 {
        for (&node, rules) in &cone {
            for &(position, rule) in rules {
                let mark = reader.mark();
                let law = Law::read(reader, &levels, expected, &goal, (node, position, rule))?;
                if let Some(law) = law {
                    law.closed(reader)?;
                }
                reader.rewind(mark);
            }
        }
    }
    Ok(height)
}

/// The height of the last step, with the check that every step names the
/// identity of what it uses.
fn height(reader: &mut Reader<'_>, explanation: &Explanation) -> Result<u32, Refusal> {
    let theory = reader.theory;
    let mut identities = explanation.identities.iter();
    reader.hold(bytes_of::<u32>(explanation.derivation.steps.len()))?;
    let mut heights: Vec<u32> = Vec::with_capacity(explanation.derivation.steps.len());
    for (index, step) in explanation.derivation.steps.iter().enumerate() {
        reader.meter.reserve(1)?;
        let place = |position: u32| usize::try_from(position).ok();
        let (used, height) = match step {
            Step::Claim(claim) => {
                let claim = place(*claim).and_then(|at| theory.claims().get(at));
                (claim.map(|claim| claim.identity), 0)
            }
            Step::Rule { rule, premises, .. } => {
                reader.meter.reserve(premises.len() as u64)?;
                let rule = place(*rule).and_then(|at| theory.rules().get(at));
                let under = |&premise: &u32| place(premise).and_then(|at| heights.get(at));
                let highest = premises.iter().filter_map(under).max();
                let height = highest.copied().unwrap_or(0).saturating_add(1);
                (rule.map(|rule| rule.identity), height)
            }
        };
        if used.is_none() || identities.next().copied() != used {
            let step = count(index);
            return Err(Mismatch::Identity { step }.into());
        }
        heights.push(height);
    }
    if identities.next().is_some() {
        let step = count(heights.len());
        return Err(Mismatch::Identity { step }.into());
    }
    heights.last().copied().ok_or(Mismatch::Empty.into())
}

/// Reads the levels. A row of several levels is at the lowest of them.
fn read<'a>(reader: &mut Reader<'_>, levels: &'a [Box<[Table]>]) -> Result<Levels<'a>, Refusal> {
    let mut held = Levels::new();
    let tables = levels.iter().map(|level| level.len()).sum();
    reader.hold(map_bytes::<(Node, Rows<'_>)>(tables))?;
    let mut position = 0;
    for (level, tables) in (0_u32..).zip(levels) {
        reader.meter.reserve(1)?;
        for table in tables {
            reader.meter.reserve(1)?;
            reader.hold(map_bytes::<(&[TermId], u32)>(table.rows.len()))?;
            let mark = reader.mark();
            let operands = signature(reader, position, table.relation)?;
            let rows = held.entry((table.sign, table.relation)).or_default();
            for (row, entries) in table.rows.iter().enumerate() {
                let read = 1_u64.saturating_add(entries.len() as u64);
                reader.meter.reserve(read)?;
                well_formed(reader.theory, position, count(row), &operands, entries)?;
                rows.entry(&**entries).or_insert(level);
            }
            reader.rewind(mark);
            position = position.saturating_add(1);
        }
    }
    Ok(held)
}

/// Finds the signed relations the question depends on. It reads every rule
/// of the theory once, and the body of each rule that concludes one of
/// those relations.
fn cone<'a>(reader: &mut Reader<'a>, goal: Node) -> Result<Cone<'a>, Refusal> {
    let mut heads = Cone::new();
    let rules = reader.theory.rules().len();
    let listed = lists_bytes::<(u32, &Rule)>(rules, rules);
    reader.hold(map_bytes::<(Node, Vec<(u32, &Rule)>)>(rules).saturating_add(listed))?;
    let mut read = 1;
    for (position, rule) in reader.theory.rules().iter().enumerate() {
        reader.meter.reserve(1)?;
        let head = crate::head(reader.theory, rule, count(position))?;
        let node = (head.sign, head.relation);
        heads.entry(node).or_default().push((count(position), rule));
        read += rule.body.len();
    }
    // Each relation of the cone is the question's or that of a body literal.
    let found = map_bytes::<Node>(read).saturating_add(lists_bytes::<Node>(1, read));
    reader.hold(found.saturating_add(map_bytes::<(Node, Vec<(u32, &Rule)>)>(read)))?;
    let mut cone = Cone::new();
    let mut seen = BTreeSet::from([goal]);
    let mut pending = vec![goal];
    while let Some(node) = pending.pop() {
        reader.meter.reserve(1)?;
        let rules = heads.remove(&node).unwrap_or_default();
        for (_, rule) in &rules {
            reader.meter.reserve(rule.body.len() as u64)?;
            for literal in &rule.body {
                let source = (literal.sign, literal.relation);
                if seen.insert(source) {
                    pending.push(source);
                }
            }
        }
        cone.insert(node, rules);
    }
    Ok(cone)
}

/// Checks that every selected asserted claim about a relation of the cone
/// is at level zero and that none states the question. Without a level
/// only the second obligation stands.
fn premises(
    reader: &mut Reader<'_>,
    cone: &Cone<'_>,
    levels: &Levels<'_>,
    number: u32,
    goal: &Ground,
) -> Result<(), Refusal> {
    for (position, claim) in reader.theory.claims().iter().enumerate() {
        reader.meter.reserve(1)?;
        let node = (claim.content.sign, claim.content.relation);
        let selected = claim.force == Force::Asserted && reader.scopes.contains(&claim.scope);
        if !selected || !cone.contains_key(&node) {
            continue;
        }
        let mark = reader.mark();
        let fact = reader.instance(&claim.content, &[])?;
        if fact == *goal {
            return Err(Mismatch::Lower { height: 0 }.into());
        }
        let level = levels
            .get(&node)
            .and_then(|rows| rows.get(&*fact.arguments));
        if number > 0 && level != Some(&0) {
            let claim = count(position);
            return Err(Mismatch::Base { claim }.into());
        }
        reader.rewind(mark);
    }
    Ok(())
}

/// One rule of the cone, read against the levels.
struct Law<'a> {
    rule: u32,
    variables: usize,
    /// The body literals, each with the rows it can read as.
    body: Vec<(Vec<Operand>, &'a Rows<'a>)>,
    head: Vec<Operand>,
    /// The rows of the relation of the head.
    holds: Option<&'a Rows<'a>>,
    /// The arguments of the question, when the head has its sign and its
    /// relation.
    goal: Option<&'a [TermId]>,
    /// The number of levels.
    levels: u32,
    /// The greatest level at which a body literal still leaves an
    /// obligation.
    limit: u32,
}

/// One body literal during the enumeration of the ways a body holds.
struct Frame<'a> {
    pattern: &'a [Operand],
    /// The values of the leading operands that are known before the
    /// literal is read. The rows that begin with them are consecutive.
    prefix: Vec<TermId>,
    rows: btree_map::Range<'a, &'a [TermId], u32>,
    /// The variables the current row of this literal bound.
    bound: Vec<usize>,
    /// The level of the current row.
    level: u32,
}

impl<'a> Frame<'a> {
    /// Opens a literal at the first row that agrees with the values its
    /// leading operands have. The caller reserves a step for the search and
    /// one for each operand before.
    fn open(pattern: &'a [Operand], rows: &'a Rows<'a>, binding: &[Option<TermId>]) -> Self {
        let known = |operand: &Operand| match *operand {
            Operand::Constant(term) => Some(term),
            Operand::Variable(variable) => {
                let place = usize::try_from(variable).ok();
                place.and_then(|at| binding.get(at)).copied().flatten()
            }
        };
        let mut prefix: Vec<TermId> = Vec::with_capacity(pattern.len());
        prefix.extend(pattern.iter().map_while(known));
        let from = Bound::Included(prefix.as_slice());
        let rows = rows.range::<[TermId], _>((from, Bound::Unbounded));
        Self {
            pattern,
            prefix,
            rows,
            bound: Vec::with_capacity(pattern.len()),
            level: 0,
        }
    }
}

impl<'a> Law<'a> {
    /// Reads a rule, or returns `None` when a body literal has no row in
    /// the levels, so the body holds in no way there.
    ///
    /// A body that holds up to the last level concludes a literal above
    /// every level. That leaves no obligation unless the head can be the
    /// question.
    fn read(
        reader: &mut Reader<'_>,
        levels: &'a Levels<'a>,
        number: u32,
        goal: &'a Ground,
        (node, position, rule): (Node, u32, &Rule),
    ) -> Result<Option<Self>, Refusal> {
        let width = count(rule.variables.len());
        reader.meter.reserve(rule.body.len() as u64)?;
        reader.hold(bytes_of::<(Vec<Operand>, &Rows<'_>)>(rule.body.len()))?;
        let mut body = Vec::with_capacity(rule.body.len());
        for literal in &rule.body {
            let Some(rows) = levels.get(&(literal.sign, literal.relation)) else {
                return Ok(None);
            };
            body.push((reader.pattern(literal, width)?, rows));
        }
        let asked = node == (goal.sign, goal.relation);
        let last = number.saturating_sub(1);
        Ok(Some(Self {
            rule: position,
            variables: rule.variables.len(),
            body,
            head: reader.pattern(crate::head(reader.theory, rule, position)?, width)?,
            holds: levels.get(&node),
            goal: asked.then_some(&*goal.arguments),
            levels: number,
            limit: if asked { last } else { last.saturating_sub(1) },
        }))
    }

    /// Checks the head for every way the body holds in the levels.
    fn closed(&self, reader: &mut Reader<'_>) -> Result<(), Refusal> {
        // Each operand can be known or bound once.
        let known = searching::<Frame<'_>, (TermId, usize), _>(&self.body);
        reader.hold(known + bindings(self.variables, &self.head))?;
        let meter = &mut *reader.meter;
        meter.reserve(self.variables as u64)?;
        let mut binding: Vec<Option<TermId>> = vec![None; self.variables];
        let mut frames: Vec<Frame<'_>> = Vec::with_capacity(self.body.len());
        let mut descend = true;
        loop {
            if descend {
                if let Some((pattern, rows)) = self.body.get(frames.len()) {
                    meter.reserve(1_u64.saturating_add(pattern.len() as u64))?;
                    frames.push(Frame::open(pattern, rows, &binding));
                } else {
                    meter.reserve(frames.len() as u64)?;
                    let highest = frames.iter().map(|frame| frame.level).max();
                    let height = highest.unwrap_or(0).saturating_add(1);
                    self.concluded(meter, &binding, height)?;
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
            let next = frame.rows.next();
            let next = next.filter(|(row, _)| row.starts_with(&frame.prefix));
            let Some((row, &level)) = next else {
                frames.pop();
                descend = false;
                continue;
            };
            meter.reserve(1_u64.saturating_add(row.len() as u64))?;
            meter.hold(Quantity::Joins, 1)?;
            frame.level = level;
            descend =
                level <= self.limit && matches(frame.pattern, row, &mut binding, &mut frame.bound);
        }
    }

    /// Checks the head under one binding of a body that gives it a
    /// derivation of a height, if the levels are exact.
    fn concluded(
        &self,
        meter: &mut dyn Meter,
        binding: &[Option<TermId>],
        height: u32,
    ) -> Result<(), Refusal> {
        meter.reserve(1_u64.saturating_add(self.head.len() as u64))?;
        let mut arguments = Vec::with_capacity(self.head.len());
        for operand in &self.head {
            arguments.push(match *operand {
                Operand::Constant(term) => term,
                Operand::Variable(variable) => value(self.rule, variable, binding)?,
            });
        }
        if self.goal == Some(arguments.as_slice()) {
            return Err(Mismatch::Lower { height }.into());
        }
        let level = self.holds.and_then(|rows| rows.get(arguments.as_slice()));
        if height < self.levels && level.is_none_or(|&level| level > height) {
            return Err(Mismatch::Level { rule: self.rule }.into());
        }
        Ok(())
    }
}
