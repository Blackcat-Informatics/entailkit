// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! One run of the withdrawal pilot. The README states the question, the
//! arms and the costs.
//!
//! `withdrawal-pilot <family> <size> <arm> <ceiling>` prints one JSON
//! object on one line, with the elapsed time, the peak resident size and
//! the major page faults that the process reads of itself. The status is 0 for a run, a refused size included,
//! 3 when an attempt gives a definitive answer the construction of the
//! theory excludes, and 2 for a usage or internal error.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::process::ExitCode;
use std::time::Instant;

use crate::arms::{Arm, Judged, Outcome, run};
use crate::theory::Family;

mod arms;
mod theory;

/// The command line.
const USAGE: &str = "usage: withdrawal-pilot <chain|fanout> <size> <rebuild|maintain> <ceiling>";
/// The status of a wrong answer.
const WRONG: u8 = 3;
/// The status of a usage or internal error.
const FAULT: u8 = 2;

/// The arguments of a run.
#[derive(Debug, Clone, Copy)]
struct Invocation {
    family: Family,
    size: u32,
    arm: Arm,
    ceiling: u64,
}

impl Invocation {
    /// Reads the four arguments.
    fn parse(arguments: &[String]) -> Option<Self> {
        let [family, size, arm, ceiling] = arguments else {
            return None;
        };
        let family = [Family::Chain, Family::Fanout]
            .into_iter()
            .find(|candidate| candidate.name() == family)?;
        let arm = [Arm::Rebuild, Arm::Maintain]
            .into_iter()
            .find(|candidate| candidate.name() == arm)?;
        Some(Self {
            family,
            size: size.parse().ok().filter(|&size| size > 0)?,
            arm,
            ceiling: ceiling.parse().ok()?,
        })
    }
}

/// A text as a JSON string.
fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for character in text.chars() {
        match character {
            '"' | '\\' => {
                out.push('\\');
                out.push(character);
            }
            control if control.is_control() => {
                // Every control character is below U+00A0, so one escape
                // holds it. Writing to a string cannot fail.
                let _ = write!(out, "\\u{:04x}", u32::from(control));
            }
            other => out.push(other),
        }
    }
    out.push('"');
    out
}

/// One attempt as a JSON object.
fn object(judged: Judged) -> String {
    let answer = judged.answer.map_or_else(|| "null".to_owned(), quoted);
    format!(
        "{{\"answer\":{answer},\"checked\":{},\"stopped\":{},\"steps\":{}}}",
        judged.checked, judged.stopped, judged.steps
    )
}

/// What is wrong with the answers, if anything: `supported` is expected
/// before the withdrawal and `neither` after it.
fn wrong(before: Judged, after: Judged) -> Option<String> {
    let found: Vec<String> = [("before", before, "supported"), ("after", after, "neither")]
        .into_iter()
        .filter_map(|(which, judged, expected)| {
            let answer = judged.answer.filter(|&answer| answer != expected)?;
            Some(format!("{which}: {answer}"))
        })
        .collect();
    (!found.is_empty()).then(|| found.join(", "))
}

/// The line of a run and its status.
fn line(invocation: Invocation) -> Result<(String, u8), String> {
    let Invocation {
        family,
        size,
        arm,
        ceiling,
    } = invocation;
    let (spent, before, after, refused, fault) = match run(family, size, arm, ceiling)? {
        Outcome::Refused(rejection) => (
            0,
            "null".to_owned(),
            "null".to_owned(),
            quoted(&rejection),
            None,
        ),
        Outcome::Ran { before, after } => (
            before
                .steps
                .checked_add(after.steps)
                .ok_or("the steps overflow")?,
            object(before),
            object(after),
            "null".to_owned(),
            wrong(before, after),
        ),
    };
    let status = if fault.is_some() { WRONG } else { 0 };
    let fault = fault.map_or_else(String::new, |fault| {
        format!(",\"wrong\":{}", quoted(&fault))
    });
    let line = format!(
        "{{\"family\":\"{}\",\"size\":{size},\"arm\":\"{}\",\"ceiling\":{ceiling},\
         \"spent\":{spent},\"before\":{before},\"after\":{after},\"refused\":{refused}{fault}}}",
        family.name(),
        arm.name(),
    );
    Ok((line, status))
}

/// The costs the process reads of itself: the time since `started`, its
/// peak resident size and its major page faults.
fn costs(started: Instant) -> Result<String, String> {
    let elapsed = started.elapsed().as_nanos();
    let status = fs::read_to_string("/proc/self/status").map_err(|error| error.to_string())?;
    let peak = status
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|number| number.parse::<u64>().ok())
        .ok_or("no peak resident size in /proc/self/status")?;
    let stat = fs::read_to_string("/proc/self/stat").map_err(|error| error.to_string())?;
    // The name of the program can hold spaces, so the fields are counted
    // from the bracket that closes it. Major faults are the tenth after it.
    let faults = stat
        .rsplit_once(')')
        .and_then(|(_, rest)| rest.split_whitespace().nth(9))
        .and_then(|number| number.parse::<u64>().ok())
        .ok_or("no major fault count in /proc/self/stat")?;
    Ok(format!(
        ",\"elapsed_ns\":{elapsed},\"peak_kb\":{peak},\"majflt\":{faults}}}"
    ))
}

/// Runs the invocation and writes its line.
#[expect(
    clippy::disallowed_methods,
    reason = "the line is the result and the package takes no console dependency"
)]
fn program() -> Result<u8, String> {
    let started = Instant::now();
    let arguments: Vec<String> = env::args_os()
        .skip(1)
        .map(|argument| argument.into_string().map_err(|_raw| USAGE.to_owned()))
        .collect::<Result<_, _>>()?;
    let invocation = Invocation::parse(&arguments).ok_or(USAGE)?;
    let (line, status) = line(invocation)?;
    let line = line.strip_suffix('}').ok_or("the line is no object")?;
    let line = format!("{line}{}", costs(started)?);
    writeln!(std::io::stdout().lock(), "{line}").map_err(|error| error.to_string())?;
    Ok(status)
}

#[expect(
    clippy::disallowed_methods,
    reason = "the package takes no console dependency"
)]
fn main() -> ExitCode {
    match program() {
        Ok(status) => ExitCode::from(status),
        Err(message) => {
            // The status reports the fault if the message cannot be written.
            let _ = writeln!(std::io::stderr().lock(), "{message}");
            ExitCode::from(FAULT)
        }
    }
}
