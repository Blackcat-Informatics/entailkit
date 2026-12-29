// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Explanations built from what an arm keeps.

use std::collections::{BTreeMap, BTreeSet};

use entailkit::{Derivation, Explanation, PreparedTheory, ScopeId, Sign, Step, Table, TermId};
use entailkit_core::Account;
use entailkit_relations::{Records, Run, Solutions};

use crate::evaluate::State;
use crate::program::{Plan, row};
use crate::tally::{Spent, count, narrow};

/// A row of a relation, with its number there.
#[derive(Debug, Clone)]
struct Fact {
    node: usize,
    number: u64,
    row: Vec<u32>,
}

/// The rule application a fact follows by: the rule, the value of each
/// variable and the number of each premise.
type Way = (u32, Vec<u32>, Vec<u64>);
/// A way by the place of its last premise of the height below and then by
/// the values of the variables the head does not hold.
type Ranked = ((usize, usize, Vec<u32>), Way);

/// The explanation of a row from a state, or `None` when the state does
/// not hold the row. The steps go to `steps`.
pub(crate) fn explanation(
    theory: &PreparedTheory,
    state: &State<'_>,
    scopes: &[ScopeId],
    goal: (usize, &[u32]),
    steps: &mut u64,
) -> Spent<Option<Explanation>> {
    let (node, row) = goal;
    let Some(number) = state.find(node, row, steps)? else {
        return Ok(None);
    };
    let mut walk = Walk {
        state,
        scopes,
        places: BTreeMap::new(),
        claims: BTreeMap::new(),
        steps: Vec::new(),
        spent: steps,
    };
    let row = row.to_vec();
    walk.fact(&Fact { node, number, row })?;
    let written = walk.steps;
    let identity = |step: &Step| match *step {
        Step::Claim(claim) => theory.claims()[claim as usize].identity,
        Step::Rule { rule, .. } => theory.rules()[rule as usize].identity,
    };
    let identities = written.iter().map(identity).collect();
    *steps += written.len() as u64;
    let height = state.height(node, number)?;
    Ok(Some(Explanation {
        derivation: Derivation {
            steps: written.into(),
        },
        identities,
        levels: levels(state, node, height, steps)?,
    }))
}

/// The walk that writes the steps of an explanation, each premise before
/// its use and each fact once.
struct Walk<'a> {
    state: &'a State<'a>,
    scopes: &'a [ScopeId],
    /// The step of each fact.
    places: BTreeMap<(usize, u64), u32>,
    /// The first claim in force for each row of a relation.
    claims: BTreeMap<usize, BTreeMap<&'a [u32], u32>>,
    steps: Vec<Step>,
    spent: &'a mut u64,
}

impl Walk<'_> {
    /// Writes the steps of a fact and returns the last.
    fn fact(&mut self, fact: &Fact) -> Spent<u32> {
        if let Some(&place) = self.places.get(&(fact.node, fact.number)) {
            return Ok(place);
        }
        let program = self.state.program;
        let height = self.state.height(fact.node, fact.number)?;
        let step = if height == 0 {
            Step::Claim(self.claim(fact)?)
        } else {
            let (rule, values, numbers) = self.way(fact, height)?;
            let plan = program.rule(rule);
            let mut premises = Vec::new();
            let mut value = |at: u32| Ok(values.get(at as usize).copied());
            for ((subgoal, pattern), number) in plan.body.iter().zip(&plan.patterns).zip(numbers) {
                premises.push(Fact {
                    node: subgoal.source,
                    number,
                    row: row(pattern, &mut value)?,
                });
            }
            let premises: Spent<Vec<u32>> = premises.iter().map(|fact| self.fact(fact)).collect();
            let premises = premises?;
            *self.spent += (values.len() + premises.len()) as u64;
            Step::Rule {
                rule,
                substitution: program.terms(&values),
                premises: premises.into(),
            }
        };
        *self.spent += 1;
        let place = narrow(self.steps.len())?;
        self.steps.push(step);
        self.places.insert((fact.node, fact.number), place);
        Ok(place)
    }

    /// The first claim in force that states a row.
    fn claim(&mut self, fact: &Fact) -> Spent<u32> {
        let stated = &self.state.program.claims[fact.node];
        let first = self.claims.entry(fact.node).or_insert_with(|| {
            *self.spent += stated.len() as u64;
            let mut first = BTreeMap::new();
            for claim in stated
                .iter()
                .filter(|claim| self.scopes.contains(&claim.scope))
            {
                first.entry(claim.row.as_slice()).or_insert(claim.claim);
            }
            first
        });
        let claim = first.get(fact.row.as_slice()).copied();
        claim.ok_or_else(|| "a stated row without a claim".to_string())
    }

    /// The rule application a fact of some height follows by. Of those
    /// whose highest premise is one below, it is the one the tie rule of
    /// the engine takes.
    fn way(&mut self, fact: &Fact, height: u32) -> Spent<Way> {
        let state = self.state;
        let mut best: Option<Ranked> = None;
        let mut offer = |plan: &Plan, values: &[u32], numbers: &[u64]| -> Spent<()> {
            let mut highest = None;
            for (place, (subgoal, &number)) in plan.body.iter().zip(numbers).enumerate() {
                let premise = state.height(subgoal.source, number)?;
                if premise >= height {
                    return Ok(());
                }
                if premise + 1 == height {
                    highest = Some(place);
                }
            }
            let Some(highest) = highest else {
                return Ok(());
            };
            let rest = plan.rest.iter().map(|&at| values[at as usize]).collect();
            let rank = (state.program.order(plan.rule), highest, rest);
            if best.as_ref().is_none_or(|(least, _)| rank < *least) {
                best = Some((rank, (plan.rule, values.to_vec(), numbers.to_vec())));
            }
            Ok(())
        };
        if let Some(ledger) = &state.ledger {
            for (rule, values, premises) in ledger.concluding(fact.node, fact.number) {
                // The words of a record, and the height of each premise.
                *self.spent += (values.len() + 2 * premises.len()) as u64;
                let numbers: Vec<u64> = premises.iter().copied().map(u64::from).collect();
                offer(state.program.rule(rule), values, &numbers)?;
            }
        } else {
            let (rule, _) = state.pair(fact.node, fact.number)?;
            *self.spent += 1;
            let plan = state.program.rule(rule);
            let solutions = joined(state, plan, &fact.row, self.spent)?;
            let mut probe = solutions.probe(&mut count(self.spent))?;
            for at in 0..solutions.len() as u64 {
                let mut spend = count(self.spent);
                let (mut values, mut numbers) = (Vec::new(), Vec::new());
                for variable in 0..narrow(plan.width)? {
                    let value = probe.value(variable, at, &mut spend)?;
                    values.push(value.ok_or("a variable without a value")?);
                }
                for literal in 1..=plan.body.len() {
                    let number = probe.fact(literal, at, &mut spend)?;
                    numbers.push(number.ok_or("a premise without a number")?);
                    spend.spend(1)?;
                }
                offer(plan, &values, &numbers)?;
            }
        }
        let (_, way) = best.ok_or("a fact without a way of its height")?;
        Ok(way)
    }
}

/// The ways the body of a rule holds whose head is a row. The first
/// literal of the solutions is the head.
fn joined(state: &State<'_>, plan: &Plan, row: &[u32], steps: &mut u64) -> Spent<Solutions> {
    let mut spend = count(steps);
    let mut records = Records::new(row.len());
    records.push(row, &mut spend)?;
    let sorted = records.sort(&mut spend)?;
    let mut pick = |group: &[u64], _: &mut _| Spent::Ok(group[0]);
    let (head, _) = sorted.run(&[], 0, &mut pick, &mut spend)?;
    let mut solutions = Solutions::start(plan.width, &mut spend)?;
    solutions = solutions.extend(&plan.pattern, &[&head], &mut spend)?;
    for (subgoal, pattern) in plan.body.iter().zip(&plan.patterns) {
        let runs: Vec<&Run> = state.extents[subgoal.source].rows.runs().collect();
        solutions = solutions.extend(pattern, &runs, &mut spend)?;
    }
    Ok(solutions)
}

/// The rows of each height below `height - 1` in the relations a relation
/// depends on.
fn levels(
    state: &State<'_>,
    node: usize,
    height: u32,
    steps: &mut u64,
) -> Spent<Box<[Box<[Table]>]>> {
    let number = height.saturating_sub(1);
    let mut levels: Vec<Vec<Table>> = Vec::new();
    levels.resize_with(number as usize, Vec::new);
    if number == 0 {
        return Ok(Box::default());
    }
    let mut cone = BTreeSet::from([node]);
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        for source in state.program.reads(node) {
            *steps += 1;
            if cone.insert(source) {
                pending.push(source);
            }
        }
    }
    for (relation, node) in state
        .program
        .relations()
        .filter(|(_, node)| cone.contains(node))
    {
        let mut held: BTreeMap<u32, Vec<Box<[TermId]>>> = BTreeMap::new();
        // One step reads the height of a row, and a row that is kept costs
        // one and one more for each of its terms.
        let mut copied = 0;
        let mut visit = |row: &[u32], place: u64, _: &mut _| {
            copied += 1;
            let height = state.height(node, place)?;
            if height < number {
                copied += 1 + row.len() as u64;
                held.entry(height)
                    .or_default()
                    .push(state.program.terms(row));
            }
            Spent::Ok(())
        };
        let mut read = 0;
        let mut spend = count(&mut read);
        for run in state.extents[node].rows.runs() {
            run.each(&mut visit, &mut spend)?;
        }
        *steps += read + copied;
        for (height, rows) in held {
            levels[height as usize].push(Table {
                sign: Sign::Positive,
                relation,
                rows: rows.into(),
            });
        }
    }
    Ok(levels.into_iter().map(Vec::into_boxed_slice).collect())
}

/// The bytes of an explanation: one for the kind of a step and for a sign,
/// four for each number and 32 for each identity. The first figure is that
/// of the steps, the second that of the identities and the levels.
pub(crate) fn bytes(explanation: &Explanation) -> (u64, u64) {
    let step = |step: &Step| match step {
        Step::Claim(_) => 5,
        Step::Rule {
            substitution,
            premises,
            ..
        } => 5 + 4 * (substitution.len() + premises.len()),
    };
    let steps: usize = explanation.derivation.steps.iter().map(step).sum();
    let table = |table: &Table| 9 + table.rows.iter().map(|row| 4 * row.len()).sum::<usize>();
    let levels = explanation.levels.iter();
    let levels: usize = levels
        .map(|level| 4 + level.iter().map(table).sum::<usize>())
        .sum();
    let identities = 32 * explanation.identities.len();
    (steps as u64, (identities + levels) as u64)
}

/// The step instances of an explanation and the rows of its levels,
/// without the order of either. Two explanations with one form have the
/// same steps and the same levels.
pub(crate) type Form = (BTreeSet<(u32, Box<[TermId]>)>, BTreeSet<(usize, String)>);

/// The form of an explanation.
pub(crate) fn form(explanation: &Explanation) -> Form {
    // A claim has no substitution, and every rule of an input has one.
    let instance = |step: &Step| match step {
        Step::Claim(claim) => (*claim, Box::default()),
        Step::Rule {
            rule, substitution, ..
        } => (*rule, substitution.clone()),
    };
    let steps = explanation.derivation.steps.iter().map(instance).collect();
    let mut rows = BTreeSet::new();
    for (level, tables) in explanation.levels.iter().enumerate() {
        for table in tables {
            let named = |row: &[TermId]| format!("{:?} {row:?}", table.relation);
            rows.extend(table.rows.iter().map(|row| (level, named(row))));
        }
    }
    (steps, rows)
}
