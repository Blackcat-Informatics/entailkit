// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Measures an ordered derivation against a proof tree and an unordered
//! graph of the same conclusion. The README states the question and the
//! comparison.
//!
//! `check` runs the reference check. `forms` runs it too and prints one
//! line for each input and form, one for each clause of the rule for
//! promotion and the verdict. The columns `nanos` and `nanos_per_step`
//! hold elapsed time, and every column before them is equal on every
//! target.
//!
//! The column `searches` counts the scope lookups of the kernel and the
//! searches of the ordering pass. The column `marks` counts the marks of
//! the ordering pass, and the kernel marks no step. A tree above the
//! ceiling has its number of steps, and `stopped` in every later column.
//!
//! The program reads no file and writes none. The README gives the
//! commands that run it.

use std::env;
use std::hint::black_box;
use std::process::ExitCode;
use std::time::Instant;

use entailkit::{Mismatch, Step};

use crate::certificate::{Certificate, Form};
use crate::engine::{Case, text};
use crate::forms::{Ordering, Tree, bytes, order, permute, unfold};
use crate::input::{Family, Input};
use crate::verdict::{Costs, Weight};

mod certificate;
mod engine;
mod forms;
mod input;
mod random;
mod reference;
mod verdict;

/// The measured sizes of each family.
const MEASURED: [(&str, Family, &[usize]); 3] = [
    ("deep", Family::Deep, &[64, 128, 256, 512]),
    ("bulk", Family::Bulk, &[64, 128, 256, 512]),
    ("doubling", Family::Doubling, &[4, 8, 12, 16, 20, 24]),
];
/// The steps above which a form is not built.
const CEILING: u64 = 1 << 20;
/// The timed checks of one form.
const RUNS: usize = 5;
/// The columns of the table.
const COLUMNS: &str = "input size form evaluation steps bytes building ordering kernel \
                       checking searches marks identity nanos nanos_per_step";

/// The measures of one form, as the columns from `steps` on, and those the
/// verdict reads.
fn measure(case: &Case, form: Form, steps: Vec<Step>) -> Result<(String, Weight), String> {
    let length = steps.len() as u64;
    let size = bytes(&steps, form == Form::Tree);
    let mut building = length;
    let mut pass = Ordering::default();
    let checked = match form {
        Form::Ordered => {
            building = 0;
            case.evidence(steps.clone())
        }
        Form::Tree => case.evidence(steps.clone()),
        Form::Unordered => {
            let standing = case.refusal(&case.evidence(steps.clone()))?;
            if !matches!(standing, Some(Mismatch::Order { .. })) {
                return Err(format!("the kernel gives {standing:?} without the pass"));
            }
            let (restored, work) = order(&steps).map_err(text)?;
            pass = work;
            case.evidence(restored)
        }
    };
    // The kernel looks up a scope for the same claim steps in any order.
    let searches = case.scope_lookups(&steps) + pass.searches;
    let kernel = case.checking_steps(&checked)?;
    let identity = checked.identity(&case.theory).map_err(text)?;
    let certificate = Certificate::new(case, form, steps);
    let mut times = [0; RUNS];
    for time in &mut times {
        let started = Instant::now();
        let refusal = black_box(&certificate).check(case)?;
        *time = started.elapsed().as_nanos();
        if let Some(refusal) = refusal {
            return Err(format!("the form is refused: {refusal:?}"));
        }
    }
    times.sort_unstable();
    let nanos = times[RUNS / 2];
    let each = nanos / u128::from(length);
    let (ordering, marks) = (pass.steps(), pass.marks);
    let weight = Weight {
        bytes: size,
        checking: ordering + kernel,
    };
    let checking = weight.checking;
    let columns = format!(
        "{length} {size} {building} {ordering} {kernel} {checking} {searches} {marks} {identity} {nanos} {each}"
    );
    Ok((columns, weight))
}

/// The lines of one input, one for each form, and what the verdict reads
/// of the input.
fn lines(name: &str, input: &Input) -> Result<(Vec<String>, Costs), String> {
    let case = Case::new(input)?;
    let answer = case.answer()?;
    let tree = unfold(&answer.candidate, CEILING).map_err(text)?;
    let (found, expected) = (tree.steps(), input.tree_steps());
    if found != expected {
        return Err(format!("the tree has {found} steps and not {expected}"));
    }
    let shuffled = permute(&answer.candidate);
    let evaluation = answer.evaluation;
    let label = format!("{name} {}", input.size);
    let (columns, ordered) = measure(&case, Form::Ordered, answer.candidate)?;
    let mut lines = vec![format!("{label} ordered {evaluation} {columns}")];
    let mut baselines = Vec::new();
    for (form, steps) in [(Form::Tree, tree), (Form::Unordered, Tree::Built(shuffled))] {
        let columns = match steps {
            Tree::Built(steps) => {
                let (columns, weight) = measure(&case, form, steps)?;
                baselines.push((form, weight));
                columns
            }
            Tree::Stopped(steps) => format!("{steps}{}", " stopped".repeat(10)),
        };
        lines.push(format!("{label} {} {evaluation} {columns}", form.name()));
    }
    let costs = Costs {
        input: label,
        evaluation,
        ordered,
        baselines,
    };
    Ok((lines, costs))
}

/// Runs the reference check and prints the measures of each form on each
/// input, the clauses and the verdict.
#[expect(clippy::print_stdout, reason = "the table is the result")]
fn forms() -> Result<(), String> {
    if let Err(error) = reference::run() {
        println!("verdict: refuse");
        return Err(format!("the reference check fails: {error}"));
    }
    println!("{COLUMNS}");
    let mut costs = Vec::new();
    for (name, family, sizes) in MEASURED {
        for &size in sizes {
            let measured = lines(name, &Input::new(family, size));
            let (table, cost) = measured.map_err(|error| format!("{name} {size}: {error}"))?;
            println!("{}", table.join("\n"));
            costs.push(cost);
        }
    }
    println!("{}", verdict::judge(&costs).join("\n"));
    Ok(())
}

#[expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "the program reports its result and its failure"
)]
fn main() -> ExitCode {
    let mut arguments = env::args().skip(1);
    let done = match (arguments.next().as_deref(), arguments.next()) {
        (Some("check"), None) => reference::run().map(|report| println!("{report}")),
        (Some("forms"), None) => forms(),
        _ => Err("usage: check | forms".to_string()),
    };
    if let Err(message) = done {
        eprintln!("{message}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
