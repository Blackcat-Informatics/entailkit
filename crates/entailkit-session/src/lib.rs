// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The step ledger and the cancellation of one attempt, and the budget
//! that several attempts share.
//!
//! A [`Ledger`] is the account of one attempt: it holds the step ceiling of
//! the request and the steps taken so far, and it is the
//! [`Meter`] that evaluation and checking charge.
//! A host stops an attempt through a [`Cancellation`], which it may share
//! and set from anywhere. The ledger reads it before every reservation, so a
//! cancelled attempt takes no step after the one in progress.
//!
//! A [`Budget`] is the account of one investigation. It grants a [`Lease`]
//! before an attempt runs, and the attempt charges the lease and cannot
//! pass it. The steps a lease leaves return to the budget when it is
//! dropped. A [`Balance`] states what is spent, reserved and left.
//!
//! The package holds no state outside the values a caller owns.

#![no_std]

extern crate alloc;

use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool, Ordering};

use entailkit_core::Bound;
use entailkit_evidence::{Charge, Meter, Spend, Stop, Work};

mod budget;

pub use budget::{Balance, Budget, Lease, STOP};

/// A flag a host sets to stop an attempt.
///
/// Clones share one flag. Setting it is permanent.
#[derive(Debug, Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);

impl Cancellation {
    /// Creates a flag that is not set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Stops every attempt that reads this flag at its next reservation.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Whether the flag is set.
    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// The account of the steps of one attempt.
///
/// Steps are charged to [`Charge::Admission`] until an operation states
/// another charge with [`Meter::attribute`].
#[derive(Debug)]
pub struct Ledger {
    ceiling: u64,
    consumed: u64,
    charge: Charge,
    spend: Spend,
    /// The steps outside admission and reading when a step was last
    /// applied, or `None` when none was.
    applied: Option<u64>,
    cancellation: Cancellation,
}

impl Ledger {
    /// Opens an account with a step ceiling and the flag that stops it.
    #[must_use]
    pub fn new(ceiling: u64, cancellation: &Cancellation) -> Self {
        Self::carrying(ceiling, Work::default(), cancellation)
    }

    /// Opens an account that continues another. The work carried from the
    /// earlier account counts toward the ceiling, so the ceiling bounds
    /// the carried work and the new work together.
    #[must_use]
    pub fn carrying(ceiling: u64, carried: Work, cancellation: &Cancellation) -> Self {
        Self {
            ceiling,
            consumed: carried.steps,
            charge: Charge::Admission,
            spend: Spend::default(),
            applied: None,
            cancellation: cancellation.clone(),
        }
    }

    /// The work taken so far. A refused reservation is not counted.
    #[must_use]
    pub const fn work(&self) -> Work {
        Work {
            steps: self.consumed,
        }
    }

    /// The step ceiling, which bounds carried work and new steps together.
    #[must_use]
    pub const fn ceiling(&self) -> u64 {
        self.ceiling
    }

    /// The steps this account granted, by charge. Work carried from an
    /// earlier account is not among them.
    #[must_use]
    pub const fn spend(&self) -> Spend {
        self.spend
    }

    /// Whether an operation applied a step to the state it keeps.
    #[must_use]
    pub const fn advanced(&self) -> bool {
        self.applied.is_some()
    }

    /// The steps outside admission and reading that were taken after the
    /// last applied step. An operation that continues from the same state
    /// takes them again.
    #[must_use]
    pub fn unapplied(&self) -> u64 {
        self.derived().saturating_sub(self.applied.unwrap_or(0))
    }

    /// The steps outside admission and reading.
    #[must_use]
    pub fn derived(&self) -> u64 {
        let read = self.spend.admission.saturating_add(self.spend.reading);
        self.spend.total().saturating_sub(read)
    }
}

impl Meter for Ledger {
    fn reserve(&mut self, steps: u64) -> Result<(), Stop> {
        if self.cancellation.is_cancelled() {
            return Err(Stop::Cancelled);
        }
        let observed = self.consumed.saturating_add(steps);
        if observed > self.ceiling {
            return Err(Stop::BudgetExhausted(Bound {
                name: "steps",
                limit: self.ceiling,
                observed,
            }));
        }
        self.consumed = observed;
        self.spend.add(self.charge, steps);
        Ok(())
    }

    fn attribute(&mut self, charge: Charge) {
        self.charge = charge;
    }

    fn applied(&mut self) {
        self.applied = Some(self.derived());
    }
}

#[cfg(test)]
mod tests {
    use super::{Cancellation, Ledger};
    use entailkit_core::Bound;
    use entailkit_evidence::{Meter, Stop, Work};

    /// BOUNDARY: a reservation that reaches the ceiling is granted, and one
    /// step more is refused with the bound and consumes nothing. A ledger
    /// that charged a refused reservation would report four steps.
    #[test]
    fn a_reservation_past_the_ceiling_is_refused_and_not_charged() {
        let mut ledger = Ledger::new(3, &Cancellation::new());
        assert_eq!(ledger.reserve(2), Ok(()));
        assert_eq!(ledger.reserve(1), Ok(()));
        let bound = Bound {
            name: "steps",
            limit: 3,
            observed: 4,
        };
        assert_eq!(ledger.reserve(1), Err(Stop::BudgetExhausted(bound)));
        assert_eq!(ledger.work(), Work { steps: 3 });
    }

    /// BOUNDARY: carried work counts toward the ceiling. An account that
    /// carries four steps under a ceiling of five grants one step more and
    /// refuses the next, and reports the carried work in its total. A
    /// ledger that started from zero would grant both.
    #[test]
    fn carried_work_counts_toward_the_ceiling() {
        let carried = Work { steps: 4 };
        let mut ledger = Ledger::carrying(5, carried, &Cancellation::new());
        assert_eq!(ledger.reserve(1), Ok(()));
        let bound = Bound {
            name: "steps",
            limit: 5,
            observed: 6,
        };
        assert_eq!(ledger.reserve(1), Err(Stop::BudgetExhausted(bound)));
        assert_eq!(ledger.work(), Work { steps: 5 });
    }

    /// INVARIANT: every reservation after the flag is set is refused,
    /// though the ledger holds its own clone of the flag, and the work taken
    /// before it stands.
    /// A ledger that read the flag only when it opened would grant the
    /// second reservation.
    #[test]
    fn a_cancelled_attempt_stops_at_its_next_reservation() {
        let cancellation = Cancellation::new();
        let mut ledger = Ledger::new(10, &cancellation);
        assert_eq!(ledger.reserve(2), Ok(()));
        cancellation.cancel();
        assert_eq!(ledger.reserve(1), Err(Stop::Cancelled));
        assert_eq!(ledger.reserve(0), Err(Stop::Cancelled));
        assert_eq!(ledger.work(), Work { steps: 2 });
    }
}
