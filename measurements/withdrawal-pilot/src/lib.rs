// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! What the measurements of a withdrawal share: the two arms, the reading
//! of a report, and the line a run prints.

use std::fmt::Write as _;
use std::fs;
use std::time::Instant;

use entailkit::{Continuation, Evaluation, Information, Report};

/// How the second attempt is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arm {
    /// A fresh investigation under what the first attempt left.
    Rebuild,
    /// A resume from the continuation of the first attempt.
    Maintain,
}

impl Arm {
    /// The name on the command line and in the output.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rebuild => "rebuild",
            Self::Maintain => "maintain",
        }
    }
}

/// What one attempt established.
#[derive(Debug, Clone, Copy)]
pub struct Judged {
    /// The answer the checked evidence establishes, if it decides one.
    pub answer: Option<&'static str>,
    /// Whether the report carries the evidence the answer rests on.
    pub checked: bool,
    /// Whether the attempt stopped at its ceiling.
    pub stopped: bool,
    /// The steps of this attempt alone.
    pub steps: u64,
}

/// One report as the run keeps it: the judgment and the continuation. The
/// evidence is dropped here.
#[derive(Debug)]
pub struct Taken {
    /// What the attempt established.
    pub judged: Judged,
    /// What a later attempt continues from.
    pub continuation: Option<Continuation>,
}

/// Reads a report of an attempt that ran.
///
/// # Errors
///
/// Returns a message when no attempt ran, when the attempt ended in a way
/// no run expects, or when the report carries more work than its total.
pub fn take(report: Report) -> Result<Taken, String> {
    let attempt = report
        .attempt
        .ok_or_else(|| format!("no attempt ran: {:?}", report.input))?;
    let stopped = match report.evaluation {
        Evaluation::Completed => false,
        Evaluation::Stopped(_) => true,
        other => return Err(format!("the attempt ended as {other:?}")),
    };
    let proof = report.proof.is_some();
    let counterproof = report.counterproof.is_some();
    let countermodel = report.countermodel.is_some();
    let (answer, checked) = match report.information {
        Information::Supported => (Some("supported"), proof && countermodel),
        Information::Opposed => (Some("opposed"), counterproof && countermodel),
        Information::Both => (Some("both"), proof && counterproof),
        Information::Neither => (Some("neither"), countermodel),
        Information::Undetermined => (None, false),
        Information::NotEvaluated => return Err("nothing was evaluated".to_owned()),
    };
    let steps = attempt
        .work
        .steps
        .checked_sub(attempt.carried.steps)
        .ok_or("carried work above the total")?;
    Ok(Taken {
        judged: Judged {
            answer,
            checked,
            stopped,
            steps,
        },
        continuation: report.continuation,
    })
}

/// A text as a JSON string.
#[must_use]
pub fn quoted(text: &str) -> String {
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
pub fn object(judged: Judged) -> String {
    let answer = judged.answer.map_or_else(|| "null".to_owned(), quoted);
    format!(
        "{{\"answer\":{answer},\"checked\":{},\"stopped\":{},\"steps\":{}}}",
        judged.checked, judged.stopped, judged.steps
    )
}

/// The costs the process reads of itself: the time since `started`, its
/// peak resident size and its major page faults. The text is the tail of a
/// JSON object: a comma, the three members and the closing brace.
///
/// # Errors
///
/// Returns a message when the process cannot read its own status.
pub fn costs(started: Instant) -> Result<String, String> {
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
