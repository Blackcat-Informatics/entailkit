// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The reference heights: two evaluations of a whole rule set in rounds,
//! which share no code with the arms. The round in which a fact first
//! appears is its minimal height.

use std::collections::BTreeMap;

use crate::input::{Atom, Input, Law, atom};

/// The rows of one relation, each with its minimal height.
type Rows = BTreeMap<Vec<usize>, u64>;

/// The facts of a model by relation, each with its minimal height.
#[derive(Debug, Default)]
pub(crate) struct Heights {
    relations: BTreeMap<&'static str, Rows>,
}

impl Heights {
    /// The claims in force, at height zero.
    fn seeded(input: &Input, audit: bool) -> Self {
        let mut heights = Self::default();
        for claim in input.claims.iter().filter(|claim| audit || !claim.audit) {
            heights.insert(claim.content.clone(), 0);
        }
        heights
    }

    fn insert(&mut self, fact: Atom, height: u64) {
        let rows = self.relations.entry(fact.relation).or_default();
        rows.entry(fact.arguments).or_insert(height);
    }

    /// The minimal height of a fact, or `None` when it does not hold.
    pub(crate) fn of(&self, fact: &Atom) -> Option<u64> {
        let rows = self.relations.get(fact.relation)?;
        rows.get(&fact.arguments).copied()
    }

    /// Every fact with its minimal height.
    pub(crate) fn facts(&self) -> impl Iterator<Item = (Atom, u64)> {
        self.relations.iter().flat_map(|(&relation, rows)| {
            rows.iter()
                .map(move |(row, &height)| (atom(relation, row.as_slice()), height))
        })
    }

    /// The number of facts.
    pub(crate) fn len(&self) -> usize {
        self.relations.values().map(Rows::len).sum()
    }

    /// The fact of greatest height among those of a binary relation whose
    /// first argument is a node, and of these the one whose second
    /// argument has the least number.
    pub(crate) fn farthest(&self, relation: &'static str, node: usize) -> Option<Atom> {
        let mut best: Option<(u64, &Vec<usize>)> = None;
        for (row, &height) in self.relations.get(relation)? {
            if row.first() == Some(&node) && best.is_none_or(|(most, _)| height > most) {
                best = Some((height, row));
            }
        }
        best.map(|(_, row)| atom(relation, row.as_slice()))
    }
}

/// An atom of a rule under an assignment of every variable.
fn ground(pattern: &Atom, values: &[usize]) -> Atom {
    let row: Vec<usize> = pattern.arguments.iter().map(|&at| values[at]).collect();
    atom(pattern.relation, row)
}

/// The heights a search finds that tries every assignment of constants to
/// the variables of every rule in each round. `audit` puts the claims of
/// that scope in force.
pub(crate) fn exhaustive(input: &Input, audit: bool) -> Heights {
    let mut heights = Heights::seeded(input, audit);
    for round in 1.. {
        let mut fresh = Vec::new();
        for law in &input.laws {
            let mut values = vec![0; law.variables];
            loop {
                let holds = |literal: &Atom| heights.of(&ground(literal, &values)).is_some();
                if law.body.iter().all(holds) {
                    let head = ground(&law.head, &values);
                    if heights.of(&head).is_none() {
                        fresh.push(head);
                    }
                }
                if !next(&mut values, input.constants) {
                    break;
                }
            }
        }
        if fresh.is_empty() {
            break;
        }
        for fact in fresh {
            heights.insert(fact, round);
        }
    }
    heights
}

/// Moves to the next assignment and returns whether there is one.
fn next(values: &mut [usize], constants: usize) -> bool {
    for value in values {
        *value += 1;
        if *value < constants {
            return true;
        }
        *value = 0;
    }
    false
}

/// The rows a round added, by relation.
type Newest = BTreeMap<&'static str, Vec<Vec<usize>>>;

/// The heights a semi-naive evaluation finds that takes the whole rule set
/// as one stratum.
pub(crate) fn semi_naive(input: &Input, audit: bool) -> Heights {
    let mut heights = Heights::seeded(input, audit);
    let mut newest = Newest::new();
    for (relation, rows) in &heights.relations {
        newest.insert(relation, rows.keys().cloned().collect());
    }
    for round in 1.. {
        let mut found = Heights::default();
        for law in &input.laws {
            for (delta, literal) in law.body.iter().enumerate() {
                if let Some(rows) = newest.get(literal.relation) {
                    let mut join = Join {
                        law,
                        delta,
                        rows,
                        heights: &heights,
                        round,
                        found: &mut found,
                    };
                    join.extend(0, &vec![None; law.variables]);
                }
            }
        }
        if found.relations.is_empty() {
            break;
        }
        newest.clear();
        for (relation, rows) in found.relations {
            newest.insert(relation, rows.keys().cloned().collect());
            heights.relations.entry(relation).or_default().extend(rows);
        }
    }
    heights
}

/// One application of a rule in a round, with one literal reading the rows
/// of the round before.
struct Join<'a> {
    law: &'a Law,
    delta: usize,
    rows: &'a [Vec<usize>],
    heights: &'a Heights,
    round: u64,
    found: &'a mut Heights,
}

impl Join<'_> {
    /// Extends an assignment by every row the literal at a place reads, and
    /// adds the head of each whole assignment that is no fact yet.
    fn extend(&mut self, place: usize, values: &[Option<usize>]) {
        let law = self.law;
        let Some(literal) = law.body.get(place) else {
            let bound: Vec<usize> = values.iter().flatten().copied().collect();
            let head = ground(&law.head, &bound);
            if self.heights.of(&head).is_none() {
                self.found.insert(head, self.round);
            }
            return;
        };
        if place == self.delta {
            for row in self.rows {
                self.step(place, literal, row, values);
            }
            return;
        }
        let Some(rows) = self.heights.relations.get(literal.relation) else {
            return;
        };
        let known = literal.arguments.iter().map_while(|&at| values[at]);
        let prefix: Vec<usize> = known.collect();
        for (row, _) in rows.range(prefix.clone()..) {
            if !row.starts_with(&prefix) {
                break;
            }
            self.step(place, literal, row, values);
        }
    }

    /// Continues with the literals after a place when a row agrees with the
    /// assignment.
    fn step(&mut self, place: usize, literal: &Atom, row: &[usize], values: &[Option<usize>]) {
        let mut longer = values.to_vec();
        for (&variable, &value) in literal.arguments.iter().zip(row) {
            if *longer[variable].get_or_insert(value) != value {
                return;
            }
        }
        self.extend(place + 1, &longer);
    }
}
