// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! Measures an ordered derivation against a proof tree and an unordered
//! graph of the same conclusion. The README states the question and the
//! comparison.
//!
//! `check` runs the reference check. `forms` prints one line for each
//! input and form. The columns `nanos` and `nanos_per_step` hold elapsed
//! time, and every column before them is equal on every target.
//!
//! The columns `searches` and `marks` count what the ordering pass does.
//! They hold `source` for a form that only the kernel checks, because the
//! source of the kernel gives them. A tree above the ceiling has its
//! number of steps, and `stopped` in every later column.
//!
//! The program reads no file and writes none. From the repository root:
//!
//! ```sh
//! cargo run --release --manifest-path measurements/derivation-forms/Cargo.toml -- check
//! cargo run --release --manifest-path measurements/derivation-forms/Cargo.toml -- forms
//! cargo build --release --target wasm32-wasip1 --manifest-path measurements/derivation-forms/Cargo.toml
//! node measurements/derivation-forms/wasi.mjs measurements/derivation-forms/target/wasm32-wasip1/release/derivation-forms.wasm forms
//! ```

use std::env;
use std::hint::black_box;
use std::process::ExitCode;
use std::time::Instant;

use entailkit::{Mismatch, Step};

use crate::certificate::{Certificate, Form};
use crate::engine::{Case, text};
use crate::forms::{Tree, bytes, order, permute, unfold};
use crate::input::{Family, Input};

mod certificate;
mod engine;
mod forms;
mod input;
mod random;
mod reference;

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

/// The measures of one form, as the columns from `steps` on.
fn measure(case: &Case, form: Form, steps: Vec<Step>) -> Result<String, String> {
    let length = steps.len() as u64;
    let size = bytes(&steps, form == Form::Tree);
    let mut building = length;
    let mut ordering = 0;
    let mut structure = "source source".to_string();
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
            ordering = work.steps();
            // The pass reaches each step by its position.
            structure = format!("0 {}", work.marks);
            case.evidence(restored)
        }
    };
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
    let checking = ordering + kernel;
    Ok(format!(
        "{length} {size} {building} {ordering} {kernel} {checking} {structure} {identity} {nanos} {each}"
    ))
}

/// The lines of one input, one for each form.
fn lines(name: &str, input: &Input) -> Result<Vec<String>, String> {
    let case = Case::new(input)?;
    let answer = case.answer()?;
    let tree = unfold(&answer.candidate, CEILING).map_err(text)?;
    let (found, expected) = (tree.steps(), input.tree_steps());
    if found != expected {
        return Err(format!("the tree has {found} steps and not {expected}"));
    }
    let shuffled = permute(&answer.candidate);
    let mut lines = Vec::new();
    for (form, steps) in [
        (Form::Ordered, Tree::Built(answer.candidate)),
        (Form::Tree, tree),
        (Form::Unordered, Tree::Built(shuffled)),
    ] {
        let measures = match steps {
            Tree::Built(steps) => measure(&case, form, steps)?,
            Tree::Stopped(steps) => format!("{steps}{}", " stopped".repeat(10)),
        };
        let (size, evaluation) = (input.size, answer.evaluation);
        lines.push(format!(
            "{name} {size} {} {evaluation} {measures}",
            form.name()
        ));
    }
    Ok(lines)
}

/// Prints the measures of each form on each input.
#[expect(clippy::print_stdout, reason = "the table is the result")]
fn forms() -> Result<(), String> {
    println!("{COLUMNS}");
    for (name, family, sizes) in MEASURED {
        for &size in sizes {
            let measured = lines(name, &Input::new(family, size));
            let measured = measured.map_err(|error| format!("{name} {size}: {error}"))?;
            println!("{}", measured.join("\n"));
        }
    }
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
