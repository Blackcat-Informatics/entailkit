// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The two attempts of a run, by arm.

use entailkit::{
    Cancellation, Continuation, Engine, Evaluation, HostGrant, Information, Input, Report,
    ScopeGrant,
};

use crate::theory::{CLAIMED, EMPTY, Family, Stated, resource};

/// How the second attempt is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arm {
    /// A fresh investigation under what the first attempt left.
    Rebuild,
    /// A resume from the continuation of the first attempt.
    Maintain,
}

impl Arm {
    /// The name on the command line and in the output.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Rebuild => "rebuild",
            Self::Maintain => "maintain",
        }
    }
}

/// What one attempt established.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Judged {
    /// The answer the checked evidence establishes, if it decides one.
    pub(crate) answer: Option<&'static str>,
    /// Whether the report carries the evidence the answer rests on.
    pub(crate) checked: bool,
    /// Whether the attempt stopped at its ceiling.
    pub(crate) stopped: bool,
    /// The steps of this attempt alone.
    pub(crate) steps: u64,
}

/// What a run produced.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// The engine does not admit the theory of this size.
    Refused(String),
    /// Both attempts ran.
    Ran {
        /// The attempt that reads the claim.
        before: Judged,
        /// The attempt that reads the empty scope.
        after: Judged,
    },
}

/// One report as the run keeps it: the judgment, the continuation and the
/// steps of the chain it belongs to. The evidence is dropped here.
struct Taken {
    judged: Judged,
    continuation: Option<Continuation>,
}

/// Reads a report of an attempt that ran.
fn take(report: Report) -> Result<Taken, String> {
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

/// Prepares the theory and makes both attempts under one total ceiling.
pub(crate) fn run(family: Family, size: u32, arm: Arm, ceiling: u64) -> Result<Outcome, String> {
    let stated = Stated::new(family, size).map_err(|error| format!("draft: {error:?}"))?;
    let engine = Engine::new(HostGrant {
        resource: resource(u64::MAX),
        scopes: ScopeGrant::Any,
    });
    let theory = match stated.prepare(&engine) {
        Ok(theory) => theory,
        Err(rejection) => return Ok(Outcome::Refused(rejection.to_string())),
    };
    let cancellation = Cancellation::new();
    let request = stated.request(CLAIMED, ceiling);
    let report = engine.investigate(&theory, &request, &cancellation);
    if let Input::Invalid(rejection) = &report.input {
        return Ok(Outcome::Refused(rejection.to_string()));
    }
    let first = take(report)?;
    let before = first.judged;
    let report = match arm {
        Arm::Rebuild => {
            // The baseline keeps nothing of the first attempt.
            drop(first.continuation);
            let left = ceiling
                .checked_sub(before.steps)
                .ok_or("the first attempt passed the ceiling")?;
            let request = stated.request(EMPTY, left);
            engine.investigate(&theory, &request, &cancellation)
        }
        Arm::Maintain => {
            let held = first.continuation.ok_or("no continuation to resume")?;
            let request = stated.request(EMPTY, ceiling);
            engine.resume(&theory, &request, held, &cancellation)
        }
    };
    if let Input::Invalid(rejection) = &report.input {
        return Err(format!("the second request was refused: {rejection}"));
    }
    let carried = report.attempt.map(|attempt| attempt.carried.steps);
    let expected = match arm {
        Arm::Rebuild => 0,
        Arm::Maintain => before.steps,
    };
    if carried != Some(expected) {
        return Err(format!("carried {carried:?}, expected {expected}"));
    }
    let after = take(report)?.judged;
    Ok(Outcome::Ran { before, after })
}
