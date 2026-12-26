// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The two attempts of a run, by arm.

use entailkit::{Cancellation, Engine, HostGrant, Input, ScopeGrant};
use withdrawal_pilot::{Arm, Judged, take};

use crate::source::{KEPT, Source, WITHDRAWN};
use crate::theory::{Stated, resource};

/// What a run produced.
#[derive(Debug)]
pub(crate) enum Outcome {
    /// The engine does not admit the theory.
    Refused(String),
    /// Both attempts ran.
    Ran {
        /// The attempt that reads both scopes.
        before: Judged,
        /// The attempt that reads `kept` alone.
        after: Judged,
    },
}

/// The engine of every run. The grant of the host binds no preparation.
pub(crate) fn host() -> Engine {
    Engine::new(HostGrant {
        resource: resource(u64::MAX),
        scopes: ScopeGrant::Any,
    })
}

/// States and prepares the theory as a run does, and makes no attempt.
///
/// Both arms prepare one theory in one way. They part at the second
/// attempt, so the load of an arm does not depend on the arm.
pub(crate) fn load(source: &Source<'_>) -> Result<(), String> {
    let stated = Stated::new(source)?;
    // A refused theory is as much a load as an admitted one.
    drop(stated.prepare(&host()));
    Ok(())
}

/// Prepares the theory and makes both attempts under one total ceiling.
pub(crate) fn run(source: &Source<'_>, arm: Arm, ceiling: u64) -> Result<Outcome, String> {
    let stated = Stated::new(source)?;
    let engine = host();
    let theory = match stated.prepare(&engine) {
        Ok(theory) => theory,
        Err(rejection) => return Ok(Outcome::Refused(rejection.to_string())),
    };
    let cancellation = Cancellation::new();
    let request = stated.request(&[KEPT, WITHDRAWN], ceiling);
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
            // An attempt that passed the ceiling leaves nothing. The run
            // delivers its line, so that the overrun is seen.
            let left = ceiling.saturating_sub(before.steps);
            let request = stated.request(&[KEPT], left);
            engine.investigate(&theory, &request, &cancellation)
        }
        Arm::Maintain => {
            let held = first.continuation.ok_or("no continuation to resume")?;
            let request = stated.request(&[KEPT], ceiling);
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
