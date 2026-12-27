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
//! dropped. A [`Balance`] states what is spent, reserved and left, and the
//! memory that the investigation holds and held at most. A value that
//! outlives its lease states its memory with a [`Retained`].
//!
//! The package holds no state outside the values a caller owns.

#![no_std]

extern crate alloc;

use alloc::sync::Arc;
use core::sync::atomic::{AtomicBool, Ordering};

use entailkit_core::{Amounts, Bound, Levels, Quantity};
use entailkit_evidence::{Charge, Meter, Spend, Stop, Work};

mod budget;

pub use budget::{Balance, Budget, Lease, Retained, STOP};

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

/// What an attempt takes over from those it continues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Carried {
    /// The steps they took.
    pub work: Work,
    /// What the later attempt starts with of each quantity: the candidate
    /// rows they compared, and the size of what they left.
    pub held: Amounts,
}

/// The memory held back to state how an attempt ended: its report and the
/// record that a later attempt continues from, with what each boxes itself.
/// The facts of a continuation are held apart from it.
///
/// Every account holds it from its start, so a memory ceiling below it stops
/// an attempt at once.
pub const CONTROL: u64 = 4096;

/// The account of the steps of one attempt, and of the other quantities it
/// holds.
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
    levels: Levels,
    cancellation: Cancellation,
}

impl Ledger {
    /// Opens an account with a step ceiling, a ceiling on each other
    /// quantity and the flag that stops it.
    #[must_use]
    pub fn new(ceiling: u64, quantities: Amounts, cancellation: &Cancellation) -> Self {
        Self::carrying(ceiling, quantities, Carried::default(), cancellation)
    }

    /// Opens an account that continues another. The work carried from the
    /// earlier account counts toward the ceiling, so the ceiling bounds
    /// the carried work and the new work together. What is held from the
    /// start counts likewise, and the levels state it also when the first
    /// reservation is refused. A ceiling below what is carried refuses the first reservation of its
    /// quantity, one of nothing included, and so does a memory ceiling below
    /// [`CONTROL`].
    #[must_use]
    pub fn carrying(
        ceiling: u64,
        quantities: Amounts,
        carried: Carried,
        cancellation: &Cancellation,
    ) -> Self {
        let kept = carried.held.of(Quantity::Memory);
        let held = carried
            .held
            .with(Quantity::Memory, kept.saturating_add(CONTROL));
        Self {
            ceiling,
            consumed: carried.work.steps,
            charge: Charge::Admission,
            spend: Spend::default(),
            applied: None,
            levels: Levels::holding(quantities, held),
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

    /// What the attempt holds of each quantity and the most it held.
    #[must_use]
    pub const fn levels(&self) -> &Levels {
        &self.levels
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

    /// The [`Ledger::derived`] steps when an operation last applied a step
    /// to the state it keeps, or `None` when none was applied.
    #[must_use]
    pub const fn applied_at(&self) -> Option<u64> {
        self.applied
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
        let sum = self.consumed.checked_add(steps);
        let Some(observed) = sum.filter(|&sum| sum <= self.ceiling) else {
            return Err(Stop::BudgetExhausted(Bound {
                name: "steps",
                limit: self.ceiling,
                observed: self.consumed.saturating_add(steps),
            }));
        };
        self.consumed = observed;
        self.spend.add(self.charge, steps);
        Ok(())
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Stop> {
        if self.cancellation.is_cancelled() {
            return Err(Stop::Cancelled);
        }
        let held = self.levels.hold(quantity, amount);
        held.map_err(Stop::BudgetExhausted)
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        self.levels.release(quantity, amount);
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
    use super::{Cancellation, Carried, Ledger};
    use entailkit_core::{Amounts, Bound, Quantity};
    use entailkit_evidence::{Meter, Stop, Work};

    /// BOUNDARY: a reservation that reaches the ceiling is granted, and one
    /// step more is refused with the bound and consumes nothing. A ledger
    /// that charged a refused reservation would report four steps.
    #[test]
    fn a_reservation_past_the_ceiling_is_refused_and_not_charged() {
        let mut ledger = Ledger::new(3, Amounts::UNBOUNDED, &Cancellation::new());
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
        let work = Work { steps: 4 };
        let carried = Carried {
            work,
            held: Amounts::default().with(Quantity::Joins, 6),
        };
        let quantities = Amounts::UNBOUNDED.with(Quantity::Joins, 7);
        let mut ledger = Ledger::carrying(5, quantities, carried, &Cancellation::new());
        assert_eq!(ledger.reserve(1), Ok(()));
        let bound = Bound {
            name: "steps",
            limit: 5,
            observed: 6,
        };
        assert_eq!(ledger.reserve(1), Err(Stop::BudgetExhausted(bound)));
        assert_eq!(ledger.work(), Work { steps: 5 });

        assert_eq!(ledger.hold(Quantity::Joins, 1), Ok(()));
        let stop = ledger.hold(Quantity::Joins, 1).unwrap_err();
        assert_eq!(stop.quantity(), Some(Quantity::Joins));
        let narrow = Amounts::UNBOUNDED.with(Quantity::Joins, 5);
        let mut ledger = Ledger::carrying(5, narrow, carried, &Cancellation::new());
        assert!(ledger.hold(Quantity::Joins, 0).is_err());
    }

    /// INVARIANT: every reservation after the flag is set is refused,
    /// though the ledger holds its own clone of the flag, and the work taken
    /// before it stands.
    /// A ledger that read the flag only when it opened would grant the
    /// second reservation.
    #[test]
    fn a_cancelled_attempt_stops_at_its_next_reservation() {
        let cancellation = Cancellation::new();
        let mut ledger = Ledger::new(10, Amounts::UNBOUNDED, &cancellation);
        assert_eq!(ledger.reserve(2), Ok(()));
        cancellation.cancel();
        assert_eq!(ledger.reserve(1), Err(Stop::Cancelled));
        assert_eq!(ledger.reserve(0), Err(Stop::Cancelled));
        assert_eq!(ledger.hold(Quantity::Facts, 0), Err(Stop::Cancelled));
        assert_eq!(ledger.work(), Work { steps: 2 });
    }
}
