// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The two attempts of a run, by arm.

use entailkit::{Cancellation, Engine, HostGrant, Input, ScopeGrant};
use withdrawal_pilot::{Arm, Judged, take};

use crate::theory::{CLAIMED, EMPTY, Family, Stated, resource};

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
