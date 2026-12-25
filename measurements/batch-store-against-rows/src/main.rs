// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Measures a batch column store against a row-at-a-time join. The
//! README states the question and the comparison.

use std::env;
use std::process::ExitCode;
use std::time::Instant;

use crate::input::{Input, Shape};
use crate::ledger::{Outcome, Step};
use crate::tally::Tally;

mod batch;
mod engine;
mod input;
mod ledger;
mod rows;
mod tally;

/// One arm: a name and its evaluation.
type Arm = (&'static str, fn(&Input, &mut Tally) -> Outcome);

/// The arms, the baseline first.
const ARMS: &[Arm] = &[("rows", rows::evaluate), ("batch", batch::evaluate)];
/// The nodes of a measured graph and the successors of a node of a bulk
/// graph.
const NODES: usize = 512;
const DEGREE: usize = 3;
/// The timed runs of one arm on one input.
const RUNS: usize = 5;

/// What one arm did on one input.
struct Measured {
    tally: Tally,
    outcome: Outcome,
    steps: Vec<Step>,
    micros: u128,
}

/// Runs one arm on one input several times and keeps the median time.
fn measure(arm: Arm, input: &Input, runs: usize) -> Result<Measured, String> {
    let mut times = Vec::new();
    let mut last = None;
    for _ in 0..runs {
        let mut tally = Tally::default();
        let started = Instant::now();
        let outcome = arm.1(input, &mut tally);
        let fact = outcome
            .question
            .ok_or(format!("{} does not hold the question", arm.0))?;
        let steps = ledger::derivation(&outcome.log, fact, &mut tally);
        times.push(started.elapsed().as_micros());
        last = Some((tally, outcome, steps));
    }
    times.sort_unstable();
    let (tally, outcome, steps) = last.ok_or("no run")?;
    let micros = times[times.len() / 2];
    Ok(Measured {
        tally,
        outcome,
        steps,
        micros,
    })
}

/// Runs some arms on one input and refuses arms that disagree.
fn compare(input: &Input, arms: &[Arm], runs: usize) -> Result<Vec<Measured>, String> {
    let mut measured = Vec::new();
    for &arm in arms {
        measured.push(measure(arm, input, runs)?);
    }
    for (other, arm) in measured.iter().zip(arms).skip(1) {
        if other.outcome.log != measured[0].outcome.log
            || other.outcome.facts != measured[0].outcome.facts
        {
            return Err(format!(
                "{} and {} keep different facts or derivations",
                arms[0].0, arm.0
            ));
        }
    }
    Ok(measured)
}

/// The arms a run covers: the one an argument names, or all.
fn chosen(name: Option<&String>) -> Result<Vec<Arm>, String> {
    let Some(name) = name else {
        return Ok(ARMS.to_vec());
    };
    let named: Vec<Arm> = ARMS.iter().copied().filter(|arm| arm.0 == name).collect();
    if named.is_empty() {
        return Err(format!("{name} is no arm"));
    }
    Ok(named)
}

/// The inputs a run covers: one arity or all, one shape or both.
fn family(arguments: &[String], nodes: usize, degree: usize) -> Result<Vec<Input>, String> {
    let arity = arguments.first().map(|text| {
        text.parse::<usize>()
            .map_err(|_| format!("{text} is no arity"))
    });
    let arity = arity.transpose()?;
    let shape = match arguments.get(1).map(String::as_str) {
        None => None,
        Some("bulk") => Some(Shape::Bulk),
        Some("deep") => Some(Shape::Deep),
        Some(other) => return Err(format!("{other} is no shape")),
    };
    let mut inputs = Vec::new();
    for arity in (2..=6).filter(|&each| arity.is_none_or(|only| only == each)) {
        for each in [Shape::Bulk, Shape::Deep] {
            if shape.is_none_or(|only| only == each) {
                inputs.push(Input::new(arity, each, nodes, degree));
            }
        }
    }
    Ok(inputs)
}

/// Checks every arm against the search from each node on tiny inputs,
/// checks the derivation of the question and refuses corrupted ones.
fn check() -> Result<(), String> {
    let mut cases = 0;
    for input in family(&[], 12, 2)? {
        let closure: Vec<Vec<u64>> = input.closure().into_iter().collect();
        for measured in compare(&input, ARMS, 1)? {
            let rows: Vec<Vec<u64>> = measured
                .outcome
                .facts
                .iter()
                .map(|(row, _)| row.clone())
                .collect();
            if rows != closure {
                return Err(format!(
                    "arity {} {}: the facts are not the closure",
                    input.arity,
                    input.shape.name()
                ));
            }
            let question = input.question();
            ledger::check(&input, &measured.steps, &question)?;
            let mut corrupted = vec![measured.steps[..measured.steps.len() - 1].to_vec()];
            for (place, step) in measured.steps.iter().enumerate() {
                if let Step::Rule {
                    rule,
                    bindings,
                    premises,
                } = step
                {
                    let mut wrong = bindings.clone();
                    wrong[bindings.len() - 1] ^= 1;
                    let mut other = premises.clone();
                    other[0] = place as u64;
                    for (bindings, premises) in
                        [(wrong, premises.clone()), (bindings.clone(), other)]
                    {
                        let mut steps = measured.steps.clone();
                        steps[place] = Step::Rule {
                            rule: *rule,
                            bindings,
                            premises,
                        };
                        corrupted.push(steps);
                    }
                }
            }
            for steps in &corrupted {
                if ledger::check(&input, steps, &question).is_ok() {
                    return Err(format!(
                        "arity {}: a corrupted derivation was accepted",
                        input.arity
                    ));
                }
                cases += 1;
            }
        }
    }
    println!("check passed: {cases} corrupted derivations refused");
    Ok(())
}

/// Prints one line for each arm on each input. A third argument names one
/// arm, which then runs alone.
fn arms(arguments: &[String]) -> Result<(), String> {
    let arms = chosen(arguments.get(2))?;
    println!("arity input arm facts search logging steps certificate checking bytes rows micros");
    for input in family(arguments, NODES, DEGREE)? {
        let question = input.question();
        for (measured, arm) in compare(&input, &arms, RUNS)?.iter().zip(&arms) {
            let Measured {
                tally,
                outcome,
                steps,
                micros,
            } = measured;
            let checking = ledger::check(&input, steps, &question)?;
            println!(
                "{} {} {} {} {} {} {} {} {checking} {} {} {micros}",
                input.arity,
                input.shape.name(),
                arm.0,
                outcome.log.len(),
                tally.search,
                tally.logging,
                tally.search + tally.logging,
                ledger::bytes(steps),
                outcome.bytes,
                outcome.rows,
            );
        }
    }
    Ok(())
}

/// Prints one line for the shipped evaluator on each input.
fn shipped(arguments: &[String]) -> Result<(), String> {
    println!("arity input steps checking proof certificate micros");
    for input in family(arguments, NODES, DEGREE)? {
        let cost = engine::run(&input)?;
        println!(
            "{} {} {} {} {} {} {}",
            input.arity,
            input.shape.name(),
            cost.steps,
            cost.checking,
            cost.proof,
            cost.bytes,
            cost.micros
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    let arguments: Vec<String> = env::args().skip(1).collect();
    let done = match arguments.first().map(String::as_str) {
        Some("check") => check(),
        Some("arms") => arms(&arguments[1..]),
        Some("engine") => shipped(&arguments[1..]),
        _ => Err(
            "usage: check | arms [arity [bulk|deep [rows|batch]]] | engine [arity [bulk|deep]]"
                .to_string(),
        ),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}
