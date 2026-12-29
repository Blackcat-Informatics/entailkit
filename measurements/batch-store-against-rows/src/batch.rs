// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The candidate arm: the batch join and the column runs of
//! `entailkit-relations`, through its public operators.
//!
//! Every literal of a body is one step of the store over all the ways the
//! literals before it hold. The commit is the one the baseline takes: it
//! sorts the candidate rows, drops those that are held, stores the rest as
//! one run and merges the settled runs by size.

use std::convert::Infallible;

use entailkit_core::{Account, Quantity};
use entailkit_relations::{Records, Run, Seek, Slot, Solutions, Sorted, Tiers, merged};

use crate::input::Input;
use crate::ledger::{DERIVED, Entry, Origin, Outcome, STATED};
use crate::tally::Tally;

/// The result of an operator whose account refuses nothing.
type Spent<T> = Result<T, Infallible>;

/// An account that adds its steps to one count and holds nothing.
struct Count<'a>(&'a mut u64);

impl Account for Count<'_> {
    type Stop = Infallible;

    fn spend(&mut self, steps: u64) -> Spent<()> {
        *self.0 += steps;
        Ok(())
    }

    fn hold(&mut self, _: Quantity, _: u64) -> Spent<()> {
        Ok(())
    }

    fn release(&mut self, _: Quantity, _: u64) {}
}

/// An account of steps that adds to one count.
fn count(total: &mut u64) -> Count<'_> {
    Count(total)
}

/// The id of a constant in the width the store holds.
fn id(value: u64) -> u32 {
    u32::try_from(value).expect("an id is below 2^32")
}

/// A pattern of variables.
fn variables(places: impl IntoIterator<Item = usize>) -> Vec<Slot<u32>> {
    let variable = |place: usize| Slot::Variable(u32::try_from(place).expect("a small rule"));
    places.into_iter().map(variable).collect()
}

/// The two rules as patterns. The rule that extends a path has the labels
/// as its first variables and then the first, the middle and the last
/// node.
struct Rules {
    /// A literal read whole: one variable for each column.
    whole: Vec<Slot<u32>>,
    /// The `edge` literal of the rule that extends a path.
    step: Vec<Slot<u32>>,
    /// The head of that rule.
    head: Vec<Slot<u32>>,
}

impl Rules {
    fn new(arity: usize) -> Self {
        let labels = 0..arity - 2;
        Self {
            whole: variables(0..arity),
            step: variables(labels.clone().chain([arity - 1, arity])),
            head: variables(labels.chain([arity - 2, arity])),
        }
    }
}

/// One application of a rule in a commit: the rule, its head and the ways
/// its body holds.
struct Part<'a> {
    rule: u32,
    head: &'a [Slot<u32>],
    solutions: Solutions,
}

/// The run of the rows no held run holds, numbered from `first` on. A row
/// keeps its first candidate: the applications are in rule order and the
/// solutions of each are in the order of the rows its literals read.
fn fresh<S>(sorted: &Sorted, held: &[&Run], first: u64, spend: &mut S) -> Spent<(Run, Vec<u64>)>
where
    S: Account<Stop = Infallible>,
{
    sorted.run(
        held,
        first,
        &mut |group: &[u64], _: &mut S| Ok(group[0]),
        spend,
    )
}

/// The rows of a run with their fact numbers.
fn listed<S>(run: &Run, spend: &mut S) -> Spent<Vec<(Vec<u64>, u64)>>
where
    S: Account<Stop = Infallible>,
{
    let mut rows = Vec::new();
    let mut read = |row: &[u32], fact: u64, _: &mut S| -> Spent<()> {
        rows.push((row.iter().map(|&value| u64::from(value)).collect(), fact));
        Ok(())
    };
    run.each(&mut read, spend)?;
    Ok(rows)
}

/// Evaluates the two rules on an input to their fixpoint.
pub fn evaluate(input: &Input, tally: &mut Tally) -> Outcome {
    match fixpoint(input, tally) {
        Ok(outcome) => outcome,
        Err(never) => match never {},
    }
}

fn fixpoint(input: &Input, tally: &mut Tally) -> Spent<Outcome> {
    let rules = Rules::new(input.arity);
    let mut log = Vec::new();
    let mut edge = Tiers::default();
    {
        let mut search = count(&mut tally.search);
        let mut records = Records::new(input.arity);
        for (claim, row) in input.rows.iter().enumerate() {
            let ids: Vec<u32> = row.iter().map(|&value| id(value)).collect();
            records.push(&ids, &mut search)?;
            log.push(Entry {
                path: false,
                row: row.clone().into(),
                origin: Origin::Stated(claim as u64),
            });
        }
        let sorted = records.sort(&mut search)?;
        let (run, _) = fresh(&sorted, &[], 0, &mut search)?;
        let push = edge.push(run, &mut search)?;
        edge.install(push, &mut search);
    }
    tally.logging += STATED * log.len() as u64;
    let mut path = Tiers::default();
    let mut first = true;
    while commit(input, &rules, &edge, &mut path, &mut log, first, tally)? > 0 {
        first = false;
    }
    let all = path.sole().expect("the last commit leaves one run");
    let facts = listed(all, &mut count(&mut 0))?;
    let question: Vec<u32> = input.question().iter().map(|&value| id(value)).collect();
    let mut logging = count(&mut tally.logging);
    let mut seek = Seek::new(all);
    let (low, high) = seek.range(&question, &mut logging)?;
    let question = if low < high {
        seek.note(low, &mut logging)?
    } else {
        None
    };
    Ok(Outcome {
        question,
        bytes: edge.bytes() + path.bytes(),
        rows: edge.rows() + path.rows(),
        facts,
        log,
    })
}

/// One commit of the `path` relation: the join of each rule, the removal
/// of duplicate and held rows, the record of each new fact and the new
/// run. It returns the number of new facts. The commit that adds none
/// merges the runs into one.
fn commit(
    input: &Input,
    rules: &Rules,
    edge: &Tiers,
    path: &mut Tiers,
    log: &mut Vec<Entry>,
    first: bool,
    tally: &mut Tally,
) -> Spent<usize> {
    let arity = input.arity;
    let edges: Vec<&Run> = edge.runs().collect();
    let mut search = count(&mut tally.search);
    let mut parts = Vec::new();
    if first {
        let solutions =
            Solutions::start(arity, &mut search)?.extend(&rules.whole, &edges, &mut search)?;
        let (rule, head) = (0, &rules.whole[..]);
        parts.push(Part {
            rule,
            head,
            solutions,
        });
    }
    let newest = [path.newest()];
    let mut solutions =
        Solutions::start(arity + 1, &mut search)?.extend(&rules.whole, &newest, &mut search)?;
    if !solutions.is_empty() {
        solutions = solutions.extend(&rules.step, &edges, &mut search)?;
    }
    let (rule, head) = (1, &rules.head[..]);
    parts.push(Part {
        rule,
        head,
        solutions,
    });
    let mut records = Records::new(arity);
    let mut ends = Vec::with_capacity(parts.len());
    for part in &parts {
        assert!(part.solutions.ordered(), "each literal reads one run");
        records.extend(&part.solutions, part.head, &mut search)?;
        ends.push(records.len());
    }
    let sorted = records.sort(&mut search)?;
    let held: Vec<&Run> = path.runs().collect();
    let (run, kept) = fresh(&sorted, &held, log.len() as u64, &mut search)?;
    record(
        arity,
        &run,
        &kept,
        &parts,
        &ends,
        log,
        &mut count(&mut tally.logging),
    )?;
    if kept.is_empty() {
        let whole = if held.len() > 1 {
            Some(merged(&held, &mut |_| true, &mut search)?)
        } else {
            None
        };
        if let Some(whole) = whole {
            path.replace(whole, &mut search);
        }
    } else {
        let push = path.push(run, &mut search)?;
        path.install(push, &mut search);
    }
    Ok(kept.len())
}

/// Records the fact of each row of a new run: the rule, the value of each
/// of its variables and the fact each body literal holds by. A fact costs
/// its four nodes besides the reads of the solution it keeps.
fn record<S>(
    arity: usize,
    run: &Run,
    kept: &[u64],
    parts: &[Part<'_>],
    ends: &[u64],
    log: &mut Vec<Entry>,
    spend: &mut S,
) -> Spent<()>
where
    S: Account<Stop = Infallible>,
{
    let middle = u32::try_from(arity - 1).expect("a small rule");
    let mut probes = Vec::with_capacity(parts.len());
    for part in parts {
        probes.push(part.solutions.probe(spend)?);
    }
    let mut kept = kept.iter();
    let mut entry = |row: &[u32], _: u64, spend: &mut S| -> Spent<()> {
        let number = *kept.next().expect("a candidate for each row");
        let part = ends.partition_point(|&end| end <= number);
        let at = number - part.checked_sub(1).map_or(0, |before| ends[before]);
        let probe = &mut probes[part];
        let row: Vec<u64> = row.iter().map(|&value| u64::from(value)).collect();
        let mut bindings = row.clone();
        let mut premises = vec![probe.fact(0, at, spend)?.expect("a fact")];
        if parts[part].rule == 1 {
            // The head holds every variable but the middle node.
            let value = probe.value(middle, at, spend)?.expect("a value");
            bindings.insert(arity - 1, u64::from(value));
            premises.push(probe.fact(1, at, spend)?.expect("a fact"));
        }
        spend.spend(DERIVED)?;
        log.push(Entry {
            path: true,
            row: row.into(),
            origin: Origin::Rule {
                rule: parts[part].rule,
                bindings: bindings.into(),
                premises: premises.into(),
            },
        });
        Ok(())
    };
    run.each(&mut entry, spend)
}
