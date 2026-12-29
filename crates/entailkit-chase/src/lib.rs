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
//! kernel accepts, and it checks the certificate before the chase runs.
//!
//! The passes live in a [`State`] that the caller keeps. A stopped chase
//! proposes nothing, and a later call continues it from the state.

#![no_std]

extern crate alloc;

mod acyclicity;
mod blocks;
mod cycles;
mod evidence;
mod joint;
mod triggers;

use alloc::vec::Vec;

use entailkit_core::{Quantity, Scratch, bytes_of};
use entailkit_datalog::{Halt, Instance, Passes};
use entailkit_evidence::{Charge, Chase, Meter, Mismatch, TerminationCertificate, Uncertain};
use entailkit_ir::{PreparedTheory, Query, ScopeId};

pub use acyclicity::certify;
pub use triggers::Firing;

/// The passes of a chase so far.
///
/// A value starts empty and is filled by [`chase`]. It is bound to the
/// prepared theory and the selected scopes of the first call that fills it.
/// Once it has [begun](State::begun), it changes only in whole steps whose
/// work is reserved first: the entry of the claims of one stratum, a commit
/// of the rules with no existential variable, the firing of every active
/// trigger of a pass together, and the end of the chase. It holds no row of
/// a firing without the others of its pass. A caller can inspect the
/// [`State::record`] and continue a stopped chase. It lives in one process
/// and has no stored form.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct State {
    /// Whether the theory was read whole and pass zero opened.
    begun: bool,
    passes: Passes,
    fired: triggers::Fired,
    /// Whether the last pass was found to leave no trigger active.
    closed: bool,
}

impl State {
    /// The fact record through the last whole step. The witness identities
    /// in it correspond to [`State::witnesses`] in order. With the
    /// `construction-exercise` feature the identities also include those of
    /// the triple terms that rules built, which the record lists by number.
    /// The others then correspond to the witnesses in order.
    #[must_use]
    pub fn record(&self) -> entailkit_datalog::FactRecord<'_> {
        self.passes.record()
    }

    /// The witnesses that entered with the rows of committed firings.
    #[must_use]
    pub fn witnesses(&self) -> &[entailkit_evidence::Witness] {
        &self.fired.witnesses
    }

    /// The firing and head atom that gave the instance a row, or `None`
    /// for a number it never received. The number is the one in
    /// [`entailkit_datalog::Origin::Given`].
    #[must_use]
    pub fn firing(&self, number: usize) -> Option<(&Firing, u32)> {
        let &(place, atom) = self.fired.heads.get(number)?;
        Some((self.fired.triggers.get(place)?, atom))
    }

    /// Whether a call read the whole theory and opened pass zero.
    ///
    /// A state that has not begun is bound to no theory and no scopes. A
    /// call that stopped before the opening was complete can leave part of
    /// it in the state. The next call discards that part and starts again.
    #[must_use]
    pub const fn begun(&self) -> bool {
        self.begun
    }

    /// The facts of every pass so far.
    #[must_use]
    pub fn facts(&self) -> u64 {
        self.passes.facts()
    }

    /// The bytes the state requests besides itself. A chase holds this
    /// memory for as long as it holds the state.
    #[must_use]
    pub fn memory(&self) -> u64 {
        self.passes.memory().saturating_add(self.fired.memory())
    }
}

/// Chases a whole theory from the asserted claims of the selected scopes.
///
/// A question changes nothing in the chase. The proposal names it, and is
/// evidence about that question alone. With no question the proposal is of
/// the rows themselves, as a materialization needs it.
///
/// The call continues from the state. A stopped call leaves a state that a
/// later call with the same theory and scopes continues, and the later call
/// takes the steps an uninterrupted call takes from that point and returns
/// the same proposal. The triggers of a pass are tested again when the call
/// before stopped among them, because none had fired. Every call reads the
/// theory and builds the proposal in full.
///
/// The call attributes the reading of the theory to [`Charge::Reading`],
/// the passes to [`Charge::Search`] and the proposal to
/// [`Charge::Evidence`]. It reports each step it applies to the state with
/// [`Meter::applied`]. The certificate is copied into the proposal and
/// compared with the rules of the theory by identity alone, and its source
/// is not compared, so a caller checks it first.
///
/// # Errors
///
/// Returns [`Halt::Stopped`] when the meter refuses a reservation;
/// [`Halt::Unsupported`] when a rule or a selected claim has an argument
/// that is neither a constant nor a rule variable, or a rule has a
/// universal variable that its body does not bind; and [`Halt::Failed`] for
/// a certificate about other rules and for a state of another theory or of
/// other scopes.
pub fn chase(
    theory: &PreparedTheory,
    question: Option<&Query>,
    premises: &[ScopeId],
    certificate: &TerminationCertificate,
    state: &mut State,
    meter: &mut dyn Meter,
) -> Result<Chase, Halt> {
    let (expected, found) = (theory.program(), certificate.program);
    if found != expected {
        let fault = Uncertain::Program { expected, found };
        return Err(Halt::Failed(Mismatch::Termination(fault)));
    }
    meter.attribute(Charge::Reading);
    if !state.begun {
        let part = state.memory();
        *state = State::default();
        meter.release(Quantity::Memory, part);
    }
    let mut instance = Instance::open(theory, premises, &mut state.passes, meter)?;
    let mut memory = Scratch::default();
    let laws = triggers::laws(theory, &mut instance, &mut memory, meter)?;
    if !state.begun {
        state.begun = true;
        meter.applied();
    }
    meter.attribute(Charge::Search);
    while !state.closed {
        instance.close(meter)?;
        let mut active = Vec::new();
        for law in &laws {
            law.active(&mut instance, &mut active, meter)?;
        }
        if active.is_empty() {
            let listed = bytes_of::<triggers::Trigger<'_>>(active.capacity());
            meter.release(Quantity::Memory, listed);
            state.closed = true;
            meter.applied();
        } else {
            state.fired.fire(active, &mut instance, meter)?;
        }
    }
    meter.attribute(Charge::Evidence);
    let question = question.map(|question| theory.terms().digest(question.goal));
    let question = question.transpose()?;
    let chase = evidence::build(question, &instance, &state.fired, certificate, meter)?;
    instance.end(meter);
    memory.end(meter);
    Ok(chase)
}
