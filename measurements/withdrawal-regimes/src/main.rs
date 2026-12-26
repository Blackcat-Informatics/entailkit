// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! One run of the withdrawal regimes. The README states the question, the
//! arms and the costs.
//!
//! `withdrawal-regimes <source-file> <rebuild|maintain> <ceiling>` prints
//! one JSON object on one line, with the elapsed time, the peak resident
//! size and the major page faults that the process reads of itself.
//! `withdrawal-regimes answers <source> <ceiling>` does the same for a
//! source that the case record states in words, with one response for each
//! judgment. With the word `load` in place of the ceiling, either form
//! prepares what the run prepares, makes no attempt and prints the costs
//! alone. The status is 0 for a run, a refused source included, and 2 for a
//! usage, source or internal error. The program knows no expected answer.

use std::env;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use withdrawal_pilot::{Arm, costs, object, quoted};

use crate::answers::Case;
use crate::arms::{Outcome, load, run};
use crate::source::Source;

mod answers;
mod arms;
mod source;
mod theory;

/// The command line.
const USAGE: &str = "usage: withdrawal-regimes <source-file> <rebuild|maintain> <ceiling|load>\n       \
                     withdrawal-regimes answers <source> <ceiling|load>";
/// The word that asks for the sources stated in words.
const ANSWERS: &str = "answers";
/// The word that stands in place of the ceiling of a load run.
const LOAD: &str = "load";
/// The status of a usage, source or internal error.
const FAULT: u8 = 2;

/// What a run reads.
#[derive(Debug, Clone, Copy)]
enum Subject<'text> {
    /// A source file, in one arm.
    File(&'text Path, Arm),
    /// A source stated in words.
    Stated(&'static Case),
}

/// The arguments of a run.
#[derive(Debug, Clone, Copy)]
struct Invocation<'text> {
    subject: Subject<'text>,
    /// The ceiling in steps, or none for a load run.
    ceiling: Option<u64>,
}

impl<'text> Invocation<'text> {
    /// Reads the three arguments.
    fn parse(arguments: &'text [String]) -> Option<Self> {
        let [first, second, last] = arguments else {
            return None;
        };
        let arm = [Arm::Rebuild, Arm::Maintain]
            .into_iter()
            .find(|candidate| candidate.name() == second);
        let subject = match arm {
            Some(arm) => Subject::File(Path::new(first), arm),
            None if first == ANSWERS => Subject::Stated(Case::find(second)?),
            None => return None,
        };
        let ceiling = if last == LOAD {
            None
        } else {
            Some(last.parse().ok()?)
        };
        Some(Self { subject, ceiling })
    }
}

/// The line of a run without its costs, or nothing for a load run.
fn line(invocation: Invocation<'_>) -> Result<Option<String>, String> {
    let Invocation { subject, ceiling } = invocation;
    match (subject, ceiling) {
        (Subject::File(path, arm), ceiling) => of_file(path, arm, ceiling),
        (Subject::Stated(case), Some(ceiling)) => of_case(case, ceiling).map(Some),
        (Subject::Stated(case), None) => case.load().map(|()| None),
    }
}

/// The line of a run on a source stated in words.
fn of_case(case: &Case, ceiling: u64) -> Result<String, String> {
    let (found, refused) = match case.run(ceiling)? {
        answers::Outcome::Refused(rejection) => (Vec::new(), quoted(&rejection)),
        answers::Outcome::Ran(found) => (found, "null".to_owned()),
    };
    let mut spent = 0_u64;
    let mut responses = Vec::with_capacity(found.len());
    for (judgment, judged) in found {
        spent = spent
            .checked_add(judged.steps)
            .ok_or("the steps overflow")?;
        responses.push(format!("{}:{}", quoted(judgment), object(judged)));
    }
    Ok(format!(
        "{{\"source\":{},\"ceiling\":{ceiling},\"spent\":{spent},\
         \"responses\":{{{}}},\"refused\":{refused}}}",
        quoted(case.name),
        responses.join(","),
    ))
}

/// The line of a run on a source file, or nothing for its load run.
fn of_file(path: &Path, arm: Arm, ceiling: Option<u64>) -> Result<Option<String>, String> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the source has no file name")?;
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let source = Source::parse(&text).map_err(|error| format!("{name}: {error}"))?;
    let Some(ceiling) = ceiling else {
        return load(&source).map(|()| None);
    };
    let (spent, before, after, refused) = match run(&source, arm, ceiling)? {
        Outcome::Refused(rejection) => {
            (0, "null".to_owned(), "null".to_owned(), quoted(&rejection))
        }
        Outcome::Ran { before, after } => (
            before
                .steps
                .checked_add(after.steps)
                .ok_or("the steps overflow")?,
            object(before),
            object(after),
            "null".to_owned(),
        ),
    };
    Ok(Some(format!(
        "{{\"source\":{},\"arm\":\"{}\",\"ceiling\":{ceiling},\
         \"spent\":{spent},\"before\":{before},\"after\":{after},\"refused\":{refused}}}",
        quoted(name),
        arm.name(),
    )))
}

/// Runs the invocation and writes its line.
#[expect(
    clippy::disallowed_methods,
    reason = "the line is the result and the package takes no console dependency"
)]
fn program() -> Result<(), String> {
    let started = Instant::now();
    let arguments: Vec<String> = env::args_os()
        .skip(1)
        .map(|argument| argument.into_string().map_err(|_raw| USAGE.to_owned()))
        .collect::<Result<_, _>>()?;
    let invocation = Invocation::parse(&arguments).ok_or(USAGE)?;
    let line = if let Some(line) = line(invocation)? {
        let open = line.strip_suffix('}').ok_or("the line is no object")?;
        format!("{open}{}", costs(started)?)
    } else {
        let costs = costs(started)?;
        let members = costs.strip_prefix(',').ok_or("the costs are no members")?;
        format!("{{{members}")
    };
    writeln!(std::io::stdout().lock(), "{line}").map_err(|error| error.to_string())?;
    Ok(())
}

#[expect(
    clippy::disallowed_methods,
    reason = "the package takes no console dependency"
)]
fn main() -> ExitCode {
    match program() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            // The status reports the fault if the message cannot be written.
            let _ = writeln!(std::io::stderr().lock(), "{message}");
            ExitCode::from(FAULT)
        }
    }
}
