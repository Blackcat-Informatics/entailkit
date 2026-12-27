// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The budget that the attempts of one investigation share.

use alloc::sync::Arc;
use core::sync::atomic::{AtomicU64, Ordering};

use entailkit_core::{Amounts, Bound, Quantity};
use entailkit_evidence::{Charge, Meter, Spend, Stop};

use crate::{Cancellation, Carried, Ledger};

/// The steps that stating a stop takes. A budget holds this much back for
/// the refusal of a lease, and each lease holds this much back for the end
/// of its attempt.
pub const STOP: u64 = 1;

/// Replaces a value with what `next` makes of it, as one exchange. Returns
/// the value that `next` refused.
fn exchange(cell: &AtomicU64, next: impl Fn(u64) -> Option<u64>) -> Result<(), u64> {
    let mut held = cell.load(Ordering::Acquire);
    while let Some(new) = next(held) {
        match cell.compare_exchange_weak(held, new, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return Ok(()),
            Err(current) => held = current,
        }
    }
    Err(held)
}

/// The account a budget and its leases share.
#[derive(Debug)]
struct Pool {
    ceiling: u64,
    /// The steps spent, leased or held back. A grant is one exchange of
    /// this value, so two leases never hold the same step.
    committed: AtomicU64,
    /// The part of `committed` held back to state that a lease was refused.
    held: AtomicU64,
    /// The steps spent, in the order of [`Charge::ALL`].
    spent: [AtomicU64; Charge::ALL.len()],
    refused: AtomicU64,
    /// The ceiling on each quantity besides steps.
    quantities: Amounts,
    /// The candidate rows that every lease compared.
    joins: AtomicU64,
}

impl Pool {
    fn record(&self, spend: &Spend) {
        for (cell, &charge) in self.spent.iter().zip(&Charge::ALL) {
            cell.fetch_add(spend.of(charge), Ordering::AcqRel);
        }
    }

    /// Adds to the joins of every lease unless the sum passes the ceiling.
    fn join(&self, amount: u64) -> Result<(), Stop> {
        let limit = self.quantities.of(Quantity::Joins);
        let within = |held: u64| held.checked_add(amount).filter(|&sum| sum <= limit);
        exchange(&self.joins, within).map_err(|held| {
            Stop::BudgetExhausted(Bound {
                name: Quantity::Joins.name(),
                limit,
                observed: held.saturating_add(amount),
            })
        })
    }
}

/// The step ceiling of one investigation and what became of its steps.
///
/// Every step below the ceiling is in one of three places: spent, reserved
/// in a lease or for a typed stop, or remaining. A budget never grants a
/// step twice and never spends past its ceiling. The leases also share the
/// ceiling on joins, which are counted where they are compared and not
/// leased. The other ceilings hold for each attempt. A budget says how much work may
/// be done and nothing about what the work may read.
#[derive(Debug)]
pub struct Budget(Arc<Pool>);

/// The state of a [`Budget`].
///
/// `spent.total()`, `reserved` and `remaining` add up to `ceiling` when no
/// other thread settles a lease during the reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Balance {
    /// The ceiling of the budget.
    pub ceiling: u64,
    /// The steps spent, by charge. The steps of a lease are counted here
    /// when the lease is settled.
    pub spent: Spend,
    /// The steps that leases hold and those held back for a typed stop.
    pub reserved: u64,
    /// The steps a new lease can still take.
    pub remaining: u64,
    /// The number of leases refused.
    pub refused: u64,
    /// The candidate rows compared so far, those of a lease in progress
    /// included.
    pub joins: u64,
}

impl Budget {
    /// Opens a budget, holds [`STOP`] steps back for a typed stop and
    /// charges the admission of the investigation.
    ///
    /// # Errors
    ///
    /// Returns [`Stop::BudgetExhausted`] for a ceiling that does not cover
    /// both.
    pub fn open(ceiling: u64, quantities: Amounts, admission: u64) -> Result<Self, Stop> {
        let taken = admission.checked_add(STOP).filter(|&sum| sum <= ceiling);
        let Some(taken) = taken else {
            return Err(exhausted(ceiling, admission.saturating_add(STOP)));
        };
        let pool = Pool {
            ceiling,
            committed: AtomicU64::new(taken),
            held: AtomicU64::new(STOP),
            spent: Default::default(),
            refused: AtomicU64::new(0),
            quantities,
            joins: AtomicU64::new(0),
        };
        let mut spend = Spend::default();
        spend.add(Charge::Admission, admission);
        pool.record(&spend);
        Ok(Self(Arc::new(pool)))
    }

    /// Grants a lease of `steps` to one attempt that carries work from the
    /// attempts it continues and stops on `cancellation`.
    ///
    /// The steps leave the budget here, before the attempt runs. Of two
    /// requests for the same last steps one receives them.
    ///
    /// # Errors
    ///
    /// Returns [`Stop::BudgetExhausted`] when fewer steps remain, or when
    /// `steps` is below the [`STOP`] steps every lease holds back. The
    /// first refusal spends the steps the budget held back for it. A later
    /// refusal states the same fact and spends nothing. A sum that no
    /// `u64` holds is refused at any ceiling, and the bound then states
    /// `u64::MAX` as the total asked for.
    pub fn grant(
        &self,
        steps: u64,
        carried: Carried,
        cancellation: &Cancellation,
    ) -> Result<Lease, Stop> {
        let pool = &self.0;
        if steps < STOP {
            self.refuse();
            return Err(exhausted(steps, STOP));
        }
        let within = |committed: u64| {
            let sum = committed.checked_add(steps);
            sum.filter(|&sum| sum <= pool.ceiling)
        };
        if let Err(committed) = exchange(&pool.committed, within) {
            self.refuse();
            return Err(exhausted(pool.ceiling, committed.saturating_add(steps)));
        }
        // A sum that saturates lowers the ceiling of the attempt and never
        // raises it above its lease.
        let ceiling = carried.work.steps.saturating_add(steps - STOP);
        Ok(Lease {
            pool: Arc::clone(pool),
            steps,
            ledger: Ledger::carrying(ceiling, pool.quantities, carried, cancellation),
            ended: Spend::default(),
        })
    }

    /// Counts a refused lease and spends the steps held back for the first.
    fn refuse(&self) {
        let pool = &self.0;
        pool.refused.fetch_add(1, Ordering::AcqRel);
        let held = pool.held.swap(0, Ordering::AcqRel);
        let mut spend = Spend::default();
        spend.add(Charge::Stop, held);
        pool.record(&spend);
    }

    /// What is spent, reserved and left.
    #[must_use]
    pub fn balance(&self) -> Balance {
        let pool = &self.0;
        let mut spent = Spend::default();
        for (cell, &charge) in pool.spent.iter().zip(&Charge::ALL) {
            spent.add(charge, cell.load(Ordering::Acquire));
        }
        let taken = pool.committed.load(Ordering::Acquire);
        Balance {
            ceiling: pool.ceiling,
            spent,
            reserved: taken.saturating_sub(spent.total()),
            remaining: pool.ceiling.saturating_sub(taken),
            refused: pool.refused.load(Ordering::Acquire),
            joins: pool.joins.load(Ordering::Acquire),
        }
    }
}

/// The stop of a request for more steps than there are.
const fn exhausted(limit: u64, observed: u64) -> Stop {
    Stop::BudgetExhausted(Bound {
        name: "steps",
        limit,
        observed,
    })
}

/// Steps of a [`Budget`] that one attempt may spend.
///
/// A lease is the [`Meter`] of its attempt. It grants all but the last
/// [`STOP`] of its steps, so an attempt that uses up its lease can still
/// state how it ended. Dropping a lease settles it: the budget records
/// what it spent and takes the rest back.
#[derive(Debug)]
pub struct Lease {
    pool: Arc<Pool>,
    steps: u64,
    ledger: Ledger,
    /// The charge of the steps held back, once the end is stated.
    ended: Spend,
}

impl Lease {
    /// The steps the budget reserved for the lease.
    #[must_use]
    pub const fn steps(&self) -> u64 {
        self.steps
    }

    /// The account of the attempt. Its ceiling bounds the carried work and
    /// the steps of the lease together.
    #[must_use]
    pub const fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    /// The steps the lease spent, by charge, with the end of the attempt
    /// when it was stated.
    #[must_use]
    pub fn spend(&self) -> Spend {
        let mut spend = self.ledger.spend();
        for charge in Charge::ALL {
            spend.add(charge, self.ended.of(charge));
        }
        spend
    }

    /// States the end of the attempt with the steps held back for it: a
    /// stop, or the delivery of a result. A cancelled attempt can still
    /// state it. The first call decides and a later one changes nothing.
    pub fn end(&mut self, stopped: bool) {
        if self.ended == Spend::default() {
            let charge = if stopped {
                Charge::Stop
            } else {
                Charge::Output
            };
            self.ended.add(charge, STOP);
        }
    }
}

impl Meter for Lease {
    fn reserve(&mut self, steps: u64) -> Result<(), Stop> {
        self.ledger.reserve(steps)
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Stop> {
        if quantity != Quantity::Joins {
            return self.ledger.hold(quantity, amount);
        }
        self.pool.join(amount)?;
        let held = self.ledger.hold(quantity, amount);
        if held.is_err() {
            self.pool.joins.fetch_sub(amount, Ordering::AcqRel);
        }
        held
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        self.ledger.release(quantity, amount);
    }

    fn attribute(&mut self, charge: Charge) {
        self.ledger.attribute(charge);
    }

    fn applied(&mut self) {
        self.ledger.applied();
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let spend = self.spend();
        self.pool.record(&spend);
        let unspent = self.steps.saturating_sub(spend.total());
        let returned = exchange(&self.pool.committed, |held| held.checked_sub(unspent));
        debug_assert!(returned.is_ok(), "the budget holds each step of a lease");
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::{Budget, Lease, exhausted};
    use crate::{Cancellation, Carried};
    use entailkit_core::{Amounts, Quantity};
    use entailkit_evidence::{Charge, Meter, Spend, Stop, Work};

    fn lease(budget: &Budget, steps: u64) -> Result<Lease, Stop> {
        budget.grant(steps, Carried::default(), &Cancellation::new())
    }

    /// INVARIANT: after 60 steps of search and 25 of checking under a
    /// ceiling of 100, two children together receive at most the 15 steps
    /// left, less the one held back for a typed stop. A budget that gave
    /// each child what its parent left would grant 28, and one that handed
    /// out the reserve would grant 15.
    #[test]
    fn two_children_share_what_search_and_checking_left() {
        let budget = Budget::open(100, Amounts::UNBOUNDED, 0).unwrap();
        let mut parent = lease(&budget, 86).unwrap();
        parent.attribute(Charge::Search);
        parent.reserve(60).unwrap();
        parent.attribute(Charge::Checking);
        parent.reserve(25).unwrap();
        drop(parent);
        let spent = Spend {
            search: 60,
            checking: 25,
            ..Spend::default()
        };
        let balance = budget.balance();
        assert_eq!((balance.spent, balance.reserved), (spent, 1));

        assert_eq!(lease(&budget, 15).unwrap_err(), exhausted(100, 101));
        let first = lease(&budget, 8).unwrap();
        assert_eq!(lease(&budget, 7).unwrap_err(), exhausted(100, 101));
        let second = lease(&budget, 6).unwrap();
        assert!(first.steps() + second.steps() <= 15);
        let balance = budget.balance();
        assert_eq!((balance.remaining, balance.reserved), (0, 14));
        assert_eq!((balance.spent.stop, balance.refused), (1, 2));
        assert_eq!(balance.spent.total() + balance.reserved, 100);
    }

    /// BOUNDARY: at the greatest ceiling a sum that does not fit is refused.
    /// One lease takes every step left, and neither a second one nor a
    /// reservation past the first is granted. Sums that stop at the greatest
    /// value would grant both, and settling would wrap the account.
    #[test]
    fn a_sum_that_does_not_fit_is_refused_at_the_greatest_ceiling() {
        let budget = Budget::open(u64::MAX, Amounts::UNBOUNDED, 4).unwrap();
        let every = u64::MAX - 5;
        assert_eq!(
            lease(&budget, u64::MAX).unwrap_err(),
            exhausted(u64::MAX, u64::MAX)
        );
        let mut first = lease(&budget, every).unwrap();
        assert!(lease(&budget, 1 << 16).is_err());
        first.attribute(Charge::Search);
        first.reserve(7).unwrap();
        assert!(first.reserve(u64::MAX).is_err());
        assert_eq!(first.spend().total(), 7);
        drop(first);
        let balance = budget.balance();
        assert_eq!((balance.spent.total(), balance.reserved), (12, 0));
        assert_eq!(balance.remaining, u64::MAX - 12);
        assert!(Budget::open(u64::MAX, Amounts::UNBOUNDED, u64::MAX).is_err());

        let carried = Carried {
            work: Work { steps: u64::MAX },
            ..Carried::default()
        };
        let mut last = budget.grant(9, carried, &Cancellation::new()).unwrap();
        assert!(last.reserve(1).is_err());
    }

    /// INVARIANT: three threads that take leases of one step until each is
    /// refused receive together every step but the reserve, and none twice.
    /// A grant that read the account and then stored it would lose the
    /// grants of the other threads and hand their steps out again.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn threads_that_compete_never_receive_a_step_twice() {
        use std::sync::Barrier;
        use std::thread;

        let ceiling = 20_001;
        let budget = Budget::open(ceiling, Amounts::UNBOUNDED, 0).unwrap();
        let start = Barrier::new(3);
        let take = || {
            start.wait();
            let mut granted = 0;
            while let Ok(mut lease) = lease(&budget, 1) {
                lease.end(false);
                granted += 1;
            }
            granted
        };
        let granted: u64 = thread::scope(|scope| {
            let takers = [0; 3].map(|_| scope.spawn(take));
            takers.map(|taker| taker.join().unwrap()).iter().sum()
        });
        assert_eq!(granted, ceiling - 1);
        assert_eq!(budget.balance().spent.total(), ceiling);
    }

    /// INVARIANT: a lease grants every step but the one that states its
    /// end, a cancelled lease can still state it, and what a lease leaves
    /// returns to the budget. A lease that let its attempt take the last
    /// step would end over its size.
    #[test]
    fn a_lease_keeps_a_step_for_its_end_and_returns_the_rest() {
        let budget = Budget::open(20, Amounts::UNBOUNDED, 3).unwrap();
        let cancellation = Cancellation::new();
        let carried = Carried {
            work: Work { steps: 7 },
            ..Carried::default()
        };
        let mut lease = budget.grant(5, carried, &cancellation).unwrap();
        lease.attribute(Charge::Search);
        assert_eq!(lease.reserve(5), Err(exhausted(11, 12)));
        assert_eq!(lease.reserve(2), Ok(()));
        cancellation.cancel();
        assert_eq!(lease.reserve(1), Err(Stop::Cancelled));
        lease.end(true);
        lease.end(false);
        assert_eq!(budget.balance().remaining, 11);
        drop(lease);
        let spent = Spend {
            admission: 3,
            search: 2,
            stop: 1,
            ..Spend::default()
        };
        assert_eq!(budget.balance().spent, spent);
        assert_eq!(budget.balance().remaining, 13);
    }

    /// INVARIANT: the leases share one ceiling on joins. A lease that
    /// continues an attempt carries its joins without adding them to the
    /// total again, and a dropped lease gives none back. A budget that gave
    /// each lease the whole ceiling would grant the last join.
    #[test]
    fn leases_share_one_ceiling_on_joins() {
        let quantities = Amounts::UNBOUNDED.with(Quantity::Joins, 10);
        let budget = Budget::open(100, quantities, 0).unwrap();
        let mut first = lease(&budget, 9).unwrap();
        first.hold(Quantity::Joins, 6).unwrap();
        drop(first);
        let carried = Carried {
            held: Amounts::default().with(Quantity::Joins, 6),
            ..Carried::default()
        };
        let mut next = budget.grant(9, carried, &Cancellation::new()).unwrap();
        let mut other = lease(&budget, 9).unwrap();
        next.hold(Quantity::Joins, 3).unwrap();
        other.hold(Quantity::Joins, 1).unwrap();
        let stop = other.hold(Quantity::Joins, 1).unwrap_err();
        assert_eq!(stop.quantity(), Some(Quantity::Joins));
        assert_eq!(budget.balance().joins, 10);
    }
}
