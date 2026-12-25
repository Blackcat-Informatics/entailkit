// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The record both arms keep of every fact, the derivation read from it
//! and the check of that derivation.

use std::collections::BTreeMap;

use crate::input::Input;
use crate::tally::{Tally, lines};

/// Where a fact came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// The claim at this position states the fact.
    Stated(u64),
    /// A rule derived the fact.
    Rule {
        /// Zero for the rule that copies an edge and one for the rule
        /// that extends a path.
        rule: u32,
        /// The value of each variable of the rule, in body order.
        bindings: Box<[u64]>,
        /// The fact each body literal holds by.
        premises: Box<[u64]>,
    },
}

/// One recorded fact. Its position in the record is its fact number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Whether the fact is a `path` row. Otherwise it is an `edge` row.
    pub path: bool,
    /// The row.
    pub row: Box<[u64]>,
    /// Where the fact came from.
    pub origin: Origin,
}

/// The nodes built for a stated fact: the entry and its row.
pub const STATED: u64 = 2;
/// The nodes built for a derived fact: the entry, its row, its bindings
/// and its premises.
pub const DERIVED: u64 = 4;

/// What one arm returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The record of every fact.
    pub log: Vec<Entry>,
    /// Every `path` row with its fact number, in row order.
    pub facts: Vec<(Vec<u64>, u64)>,
    /// The bytes of the relation stores at the fixpoint.
    pub bytes: u64,
    /// The rows of the relation stores at the fixpoint.
    pub rows: u64,
    /// The fact number of the question, when it holds.
    pub question: Option<u64>,
}

/// One step of a derivation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// The claim at this position.
    Claim(u64),
    /// An instance of a rule over earlier steps.
    Rule {
        /// The rule.
        rule: u32,
        /// The value of each variable of the rule.
        bindings: Box<[u64]>,
        /// The earlier step each body literal holds by.
        premises: Box<[u64]>,
    },
}

impl Step {
    /// The bytes of a step: one for its kind and four for each number.
    pub fn bytes(&self) -> u64 {
        match self {
            Self::Claim(_) => 5,
            Self::Rule {
                bindings, premises, ..
            } => 5 + 4 * (bindings.len() + premises.len()) as u64,
        }
    }
}

/// The derivation of one fact: the facts it rests on in fact order, each
/// a step that names earlier steps. Reading an entry costs its two
/// nodes, as logging work.
pub fn derivation(log: &[Entry], fact: u64, tally: &mut Tally) -> Vec<Step> {
    let mut wanted = BTreeMap::new();
    let mut stack = vec![fact];
    while let Some(next) = stack.pop() {
        if wanted.insert(next, 0_u64).is_none() {
            tally.logging += 2;
            if let Origin::Rule { premises, .. } = &log[next as usize].origin {
                stack.extend(premises.iter().copied());
            }
        }
    }
    for (place, step) in wanted.values_mut().enumerate() {
        *step = place as u64;
    }
    let mut steps = Vec::with_capacity(wanted.len());
    for &number in wanted.keys() {
        tally.logging += 2;
        steps.push(match &log[number as usize].origin {
            Origin::Stated(claim) => Step::Claim(*claim),
            Origin::Rule {
                rule,
                bindings,
                premises,
            } => Step::Rule {
                rule: *rule,
                bindings: bindings.clone(),
                premises: premises.iter().map(|premise| wanted[premise]).collect(),
            },
        });
    }
    steps
}

/// The bytes of a derivation.
pub fn bytes(steps: &[Step]) -> u64 {
    steps.iter().map(Step::bytes).sum()
}

/// Checks a derivation of a `path` row against the claims and the two
/// rules, and returns the steps of the check. The check searches for
/// nothing: every step names what it rests on.
///
/// # Errors
///
/// Returns the first obligation a step fails.
pub fn check(input: &Input, steps: &[Step], question: &[u64]) -> Result<u64, String> {
    let arity = input.arity;
    let mut cost = 0;
    let mut held: Vec<(bool, Vec<u64>)> = Vec::with_capacity(steps.len());
    for (place, step) in steps.iter().enumerate() {
        cost += lines(step.bytes());
        let conclusion = match step {
            Step::Claim(claim) => {
                cost += 1;
                let row = input.rows.get(*claim as usize);
                (
                    false,
                    row.ok_or(format!("step {place} names no claim"))?.clone(),
                )
            }
            Step::Rule {
                rule,
                bindings,
                premises,
            } => {
                cost += premises.len() as u64;
                let rests = |premise: u64, path: bool, row: &[u64]| {
                    held.get(premise as usize)
                        .is_some_and(|(kind, earlier)| *kind == path && earlier == row)
                };
                match (*rule, &**premises) {
                    (0, &[edge]) if bindings.len() == arity => {
                        if !rests(edge, false, bindings) {
                            return Err(format!("step {place} does not rest on its edge"));
                        }
                        (true, bindings.to_vec())
                    }
                    (1, &[path, edge]) if bindings.len() == arity + 1 => {
                        let (labels, ends) = bindings.split_at(arity - 2);
                        let row = |from: u64, to: u64| [labels, &[from, to]].concat();
                        if !rests(path, true, &row(ends[0], ends[1])) {
                            return Err(format!("step {place} does not rest on its path"));
                        }
                        if !rests(edge, false, &row(ends[1], ends[2])) {
                            return Err(format!("step {place} does not rest on its edge"));
                        }
                        (true, row(ends[0], ends[2]))
                    }
                    _ => return Err(format!("step {place} is no instance of a rule")),
                }
            }
        };
        cost += 1;
        held.push(conclusion);
    }
    match held.last() {
        Some((true, row)) if row == question => Ok(cost),
        _ => Err("the derivation does not end in the question".to_string()),
    }
}
