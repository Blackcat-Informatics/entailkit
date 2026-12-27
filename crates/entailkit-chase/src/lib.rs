// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The restricted chase of existential rules under a termination
//! certificate.
//!
//! [`certify`] searches for a [`TerminationCertificate`] of the rules of a
//! theory, and [`chase`] runs only with one. It tries weak acyclicity, joint
//! acyclicity and restricted joint acyclicity in this order. Rules that no
//! criterion certifies are refused before any pass. The refusal states that
//! no certificate was found. It does not state that the chase diverges.
//!
//! The chase follows the schedule
//! [`SCHEDULE`](entailkit_evidence::SCHEDULE). A pass closes the rows under
//! the rules with no existential variable, by the rounds of
//! `entailkit-datalog`. It then tests every trigger against that closed
//! instance: a choice of the values that the body of an existential rule
//! shares with its head. A trigger is active when no values of the
//! existential variables make every head atom a row. All active triggers
//! fire together, each with a new witness for each existential variable and
//! with every atom of its head. The passes repeat until no trigger is
//! active.
//!
//! No test sees a row that the same pass adds, so the rows do not depend on
//! the order of the rules, the claims or the triggers. The cost is that two
//! triggers of one pass can each create a witness where one after the other
//! would create one.
//!
//! The result is a [`Chase`]: a proposal that carries its certificate and
//! its steps. This package decides nothing. A caller reports only what the
//! kernel accepts, and it checks the certificate before the chase runs. A
//! chase that stops returns nothing and has no continuation.

#![no_std]

extern crate alloc;

mod acyclicity;
mod blocks;
mod cycles;
mod evidence;
mod joint;
mod triggers;

use alloc::vec::Vec;

use entailkit_datalog::{Halt, Instance};
use entailkit_evidence::{Charge, Chase, Meter, Mismatch, TerminationCertificate, Uncertain};
use entailkit_ir::{PreparedTheory, ScopeId};

pub use acyclicity::certify;

/// Chases a whole theory from the asserted claims of the selected scopes.
///
/// The call attributes the reading of the theory to [`Charge::Reading`],
/// the passes to [`Charge::Search`] and the proposal to
/// [`Charge::Evidence`]. The certificate is carried into the proposal and
/// compared with the rules of the theory by identity alone, so a caller
/// checks it first.
///
/// # Errors
///
/// Returns [`Halt::Stopped`] when the meter refuses a reservation;
/// [`Halt::Unsupported`] when a rule or a selected claim has an argument
/// that is neither a constant nor a rule variable, or a rule has a
/// universal variable that its body does not bind; and [`Halt::Failed`] for
/// a certificate about other rules.
pub fn chase(
    theory: &PreparedTheory,
    premises: &[ScopeId],
    certificate: TerminationCertificate,
    meter: &mut dyn Meter,
) -> Result<Chase, Halt> {
    let (expected, found) = (theory.program(), certificate.program);
    if found != expected {
        let fault = Uncertain::Program { expected, found };
        return Err(Halt::Failed(Mismatch::Termination(fault)));
    }
    meter.attribute(Charge::Reading);
    let mut instance = Instance::open(theory, premises, meter)?;
    let laws = triggers::laws(theory, &instance, meter)?;
    meter.attribute(Charge::Search);
    let mut fired = triggers::Fired::default();
    loop {
        instance.close(meter)?;
        let mut active = Vec::new();
        for law in &laws {
            law.active(&mut instance, &mut active, meter)?;
        }
        if active.is_empty() {
            break;
        }
        fired.fire(active, &mut instance, meter)?;
    }
    meter.attribute(Charge::Evidence);
    evidence::build(&instance, fired, certificate, meter)
}
