// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! One run of the withdrawal regimes pilot. The README states the
//! question, the arms and the costs.
//!
//! `withdrawal-regimes <source-file> <rebuild|maintain> <ceiling>` prints
//! one JSON object on one line, with the elapsed time, the peak resident
//! size and the major page faults that the process reads of itself. The
//! status is 0 for a run, a refused source included, and 2 for a usage,
//! source or internal error. The program knows no expected answer.

use std::env;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use withdrawal_pilot::{Arm, costs, object, quoted};

use crate::arms::{Outcome, run};
use crate::source::Source;

mod arms;
mod source;
mod theory;

/// The command line.
const USAGE: &str = "usage: withdrawal-regimes <source-file> <rebuild|maintain> <ceiling>";
/// The status of a usage, source or internal error.
const FAULT: u8 = 2;

/// The arguments of a run.
#[derive(Debug, Clone, Copy)]
struct Invocation<'text> {
    path: &'text Path,
    arm: Arm,
    ceiling: u64,
}

impl<'text> Invocation<'text> {
    /// Reads the three arguments.
    fn parse(arguments: &'text [String]) -> Option<Self> {
        let [path, arm, ceiling] = arguments else {
            return None;
        };
        let arm = [Arm::Rebuild, Arm::Maintain]
            .into_iter()
            .find(|candidate| candidate.name() == arm)?;
        Some(Self {
            path: Path::new(path),
            arm,
            ceiling: ceiling.parse().ok()?,
        })
    }
}

/// The line of a run.
fn line(invocation: Invocation<'_>) -> Result<String, String> {
    let Invocation { path, arm, ceiling } = invocation;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("the source has no file name")?;
    let text = fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let source = Source::parse(&text).map_err(|error| format!("{name}: {error}"))?;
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
    Ok(format!(
        "{{\"source\":{},\"arm\":\"{}\",\"ceiling\":{ceiling},\
         \"spent\":{spent},\"before\":{before},\"after\":{after},\"refused\":{refused}}}",
        quoted(name),
        arm.name(),
    ))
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
    let line = line(invocation)?;
    let line = line.strip_suffix('}').ok_or("the line is no object")?;
    let line = format!("{line}{}", costs(started)?);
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
