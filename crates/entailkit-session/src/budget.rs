// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The budget that the attempts of one investigation share.

use alloc::sync::Arc;
use core::sync::atomic::{AtomicU64, Ordering};

use entailkit_core::{Amounts, Bound, Quantity};
use entailkit_evidence::{Charge, Meter, Spend, Stop};

use crate::{CONTROL, Cancellation, Carried, Ledger};

mod retained;

pub use retained::Retained;

/// The steps that stating a stop takes. A budget holds this much back for
/// the refusal of a lease, and each lease holds this much back for the end
/// of its attempt.
pub const STOP: u64 = 1;

/// Replaces a value with what `next` makes of it, as one exchange. Returns
/// the new value, or the value that `next` refused.
fn exchange(cell: &AtomicU64, next: impl Fn(u64) -> Option<u64>) -> Result<u64, u64> {
    let mut held = cell.load(Ordering::Acquire);
    while let Some(new) = next(held) {
        match cell.compare_exchange_weak(held, new, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return Ok(new),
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
    /// The memory held now: the control space of the budget, what each
    /// lease holds and what each [`Retained`] states.
    memory: AtomicU64,
    /// The most that `memory` was.
    peak: AtomicU64,
    /// The part of `memory` that a [`Retained`] states.
    retained: AtomicU64,
}

impl Pool {
    fn record(&self, spend: &Spend) {
        for (cell, &charge) in self.spent.iter().zip(&Charge::ALL) {
            cell.fetch_add(spend.of(charge), Ordering::AcqRel);
        }
    }

    /// What every lease holds together of a quantity whose ceiling they
    /// share.
    const fn shared(&self, quantity: Quantity) -> Option<&AtomicU64> {
        match quantity {
            Quantity::Joins => Some(&self.joins),
            Quantity::Memory => Some(&self.memory),
            _ => None,
        }
    }

    /// Adds to a shared quantity unless the sum passes the ceiling. Returns
    /// the sum.
    fn take(&self, cell: &AtomicU64, quantity: Quantity, amount: u64) -> Result<u64, Stop> {
        let limit = self.quantities.limit(quantity);
        let within = |held: u64| held.checked_add(amount).filter(|&sum| sum <= limit);
        exchange(cell, within).map_err(|held| {
            Stop::BudgetExhausted(Bound {
                name: quantity.name(),
                limit,
                observed: held.saturating_add(amount),
            })
        })
    }

    /// Takes away from the memory held.
    fn give_back(&self, bytes: u64) {
        let before = self.memory.fetch_sub(bytes, Ordering::AcqRel);
        debug_assert!(before >= bytes, "each charge is released only once");
    }
}

/// The step ceiling of one investigation and what became of its steps.
///
/// Every step below the ceiling is in one of three places: spent, reserved
/// in a lease or for a typed stop, or remaining. A budget never grants a
/// step twice and never spends past its ceiling. The leases also share the
/// ceilings on joins and on memory, which are counted where they are taken
/// and not leased. The other ceilings hold for each attempt. A budget says
/// how much work may be done and nothing about what the work may read.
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
    /// The memory held now: the control space of the budget, what the
    /// leases hold and what is retained.
    pub memory: u64,
    /// The most memory held at one time.
    pub peak_memory: u64,
    /// The part of `memory` that no lease holds, stated by a [`Retained`].
    pub retained: u64,
}

impl Budget {
    /// Opens a budget, holds [`STOP`] steps and [`CONTROL`] bytes back for a
    /// typed stop and charges the admission of the investigation.
    ///
    /// # Errors
    ///
    /// Returns [`Stop::BudgetExhausted`] for a ceiling that does not cover
    /// them.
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
            memory: AtomicU64::new(0),
            peak: AtomicU64::new(CONTROL),
            retained: AtomicU64::new(0),
        };
        pool.take(&pool.memory, Quantity::Memory, CONTROL)?;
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
    /// The lease holds [`CONTROL`] bytes for the end of its attempt. The
    /// memory it carries is that of a [`Retained`], which states it until
    /// [`Lease::take_over`].
    ///
    /// # Errors
    ///
    /// Returns [`Stop::BudgetExhausted`] when fewer steps remain, when
    /// `steps` is below the [`STOP`] steps every lease holds back, or when
    /// the held or carried memory leaves no room for the control space. The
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
        let carried_bytes = carried.held.of(Quantity::Memory);
        let limit = pool.quantities.limit(Quantity::Memory);
        if carried_bytes > limit - CONTROL {
            self.refuse();
            return Err(Stop::BudgetExhausted(Bound {
                name: Quantity::Memory.name(),
                limit,
                observed: carried_bytes.saturating_add(CONTROL),
            }));
        }
        let memory = pool.take(&pool.memory, Quantity::Memory, CONTROL);
        let memory = memory.inspect_err(|_| self.refuse())?;
        let within = |committed: u64| {
            let sum = committed.checked_add(steps);
            sum.filter(|&sum| sum <= pool.ceiling)
        };
        if let Err(committed) = exchange(&pool.committed, within) {
            pool.give_back(CONTROL);
            self.refuse();
            return Err(exhausted(pool.ceiling, committed.saturating_add(steps)));
        }
        pool.peak.fetch_max(memory, Ordering::AcqRel);
        // A sum that saturates lowers the ceiling of the attempt and never
        // raises it above its lease.
        let ceiling = carried.work.steps.saturating_add(steps - STOP);
        Ok(Lease {
            pool: Arc::clone(pool),
            steps,
            ledger: Ledger::carrying(ceiling, pool.quantities, carried, cancellation),
            ended: Spend::default(),
            apart: carried.held.of(Quantity::Memory),
        })
    }

    /// States bytes that the investigation keeps outside its leases.
    ///
    /// # Errors
    ///
    /// Returns [`Stop::BudgetExhausted`] when the memory held would pass the
    /// ceiling. The budget is then as it was.
    pub fn retain(&self, bytes: u64) -> Result<Retained, Stop> {
        Retained::reserve(&self.0, bytes)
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
            memory: pool.memory.load(Ordering::Acquire),
            peak_memory: pool.peak.load(Ordering::Acquire),
            retained: pool.retained.load(Ordering::Acquire),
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
/// what it spent, and takes back the rest and the memory it held.
#[derive(Debug)]
pub struct Lease {
    pool: Arc<Pool>,
    steps: u64,
    ledger: Ledger,
    /// The charge of the steps held back, once the end is stated.
    ended: Spend,
    /// The part of the memory on the ledger that a [`Retained`] states and
    /// the lease therefore does not.
    apart: u64,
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

    /// The memory that the lease itself states on the budget.
    fn own(&self) -> u64 {
        let held = self.ledger.levels().held().of(Quantity::Memory);
        held.saturating_sub(self.apart)
    }

    /// Takes over the memory that the attempt carries from what stated it.
    /// What was stated beyond the size that the lease carries goes back to
    /// the budget, and one of another budget is dropped.
    pub fn take_over(&mut self, retained: Retained) {
        if retained.of(&self.pool) {
            let stated = retained.end();
            let taken = stated.min(self.apart);
            self.apart -= taken;
            self.pool.give_back(stated - taken);
        }
    }

    /// Hands some of the memory that the lease holds to a value that
    /// outlives it. The memory held stays as it is. A request for more than
    /// the lease holds is given what it holds. The lease no longer owns
    /// those bytes, even if the value is dropped before the lease ends.
    #[must_use]
    pub fn hand_over(&mut self, bytes: u64) -> Retained {
        let given = bytes.min(self.own());
        self.apart += given;
        Retained::holding(&self.pool, given)
    }

    /// Adds a handover to the memory of a value on this budget. As with
    /// [`Lease::hand_over`], at most the bytes the lease holds are given.
    /// A value on another budget receives nothing.
    pub fn hand_over_to(&mut self, retained: &mut Retained, bytes: u64) {
        if retained.of(&self.pool) {
            let given = bytes.min(self.own());
            self.apart += given;
            retained.extend(given);
        }
    }
}

impl Meter for Lease {
    fn reserve(&mut self, steps: u64) -> Result<(), Stop> {
        self.ledger.reserve(steps)
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Stop> {
        let Some(cell) = self.pool.shared(quantity) else {
            return self.ledger.hold(quantity, amount);
        };
        // As on a ledger, a cancelled attempt takes nothing, not even for
        // the moment in which a sibling could need it.
        if self.ledger.cancellation.is_cancelled() {
            return Err(Stop::Cancelled);
        }
        let sum = self.pool.take(cell, quantity, amount)?;
        let held = self.ledger.hold(quantity, amount);
        if held.is_err() {
            if quantity == Quantity::Memory {
                self.pool.give_back(amount);
            } else {
                cell.fetch_sub(amount, Ordering::AcqRel);
            }
        } else if quantity == Quantity::Memory {
            self.pool.peak.fetch_max(sum, Ordering::AcqRel);
        }
        held
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        let before = self.own();
        self.ledger.release(quantity, amount);
        if quantity == Quantity::Memory {
            // What another value states is not the lease's to give back.
            let held = self.ledger.levels().held().of(Quantity::Memory);
            self.apart = self.apart.min(held);
            self.pool.give_back(before - self.own());
        }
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
        self.pool.give_back(self.own());
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use super::{Balance, Budget, Lease, exhausted};
    use crate::{CONTROL, Cancellation, Carried};
    use entailkit_core::{ADDRESSABLE, Amounts, Quantity};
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

    /// INVARIANT: a cancelled lease says that it was cancelled, also when what
    /// it asks for is exhausted, and takes nothing. A lease that asked the
    /// budget first would name the ceiling, which a larger grant would not
    /// help.
    #[test]
    fn a_cancelled_lease_reports_its_cancellation_before_an_exhausted_ceiling() {
        let quantities = Amounts::UNBOUNDED
            .with(Quantity::Joins, 10)
            .with(Quantity::Memory, 3 * CONTROL);
        let budget = Budget::open(100, quantities, 0).unwrap();
        let mut sibling = lease(&budget, 9).unwrap();
        sibling.hold(Quantity::Joins, 10).unwrap();
        let flag = Cancellation::new();
        let mut late = budget.grant(9, Carried::default(), &flag).unwrap();
        for quantity in [Quantity::Joins, Quantity::Memory] {
            let stop = late.hold(quantity, 1).unwrap_err();
            assert_eq!(stop.quantity(), Some(quantity));
        }
        flag.cancel();
        let before = budget.balance();
        for quantity in [Quantity::Joins, Quantity::Memory] {
            assert_eq!(late.hold(quantity, 1), Err(Stop::Cancelled));
        }
        assert_eq!(budget.balance(), before);
    }

    /// INVARIANT: leases and what outlives them share one ceiling on memory,
    /// and each byte counts once. What a lease hands over stays held when it
    /// ends, a clone counts again, and a lease that takes one over does not.
    /// A refusal takes nothing and leaves the peak. When everything is
    /// dropped the control space of the budget is left. A budget that gave
    /// each lease the whole ceiling would grant every hold here.
    #[test]
    fn leases_and_what_outlives_them_share_one_ceiling_on_memory() {
        let quantities = Amounts::UNBOUNDED.with(Quantity::Memory, 3 * CONTROL + 100);
        let budget = Budget::open(100, quantities, 0).unwrap();
        let state = |budget: &Budget| {
            let Balance {
                memory, retained, ..
            } = budget.balance();
            (memory - CONTROL, retained)
        };
        let mut first = lease(&budget, 9).unwrap();
        first.hold(Quantity::Memory, 70).unwrap();
        let kept = first.hand_over(30);
        assert_eq!(state(&budget), (CONTROL + 70, 30));
        drop(first);
        assert_eq!(state(&budget), (30, 30));

        let copy = kept.try_clone().unwrap();
        assert_eq!((copy == kept, state(&budget)), (true, (60, 60)));
        let carried = Carried {
            held: Amounts::default().with(Quantity::Memory, 30),
            ..Carried::default()
        };
        let mut next = budget.grant(9, carried, &Cancellation::new()).unwrap();
        next.take_over(kept);
        assert_eq!(state(&budget), (CONTROL + 60, 30));
        let mut other = lease(&budget, 9).unwrap();
        other.hold(Quantity::Memory, 40).unwrap();
        let peak = budget.balance().peak_memory;
        assert_eq!(peak, 3 * CONTROL + 100);
        let stop = next.hold(Quantity::Memory, 1).unwrap_err();
        assert_eq!(stop.quantity(), Some(Quantity::Memory));
        let before = budget.balance().remaining;
        let stop = lease(&budget, 9).unwrap_err();
        assert_eq!(stop.quantity(), Some(Quantity::Memory));
        assert_eq!(budget.balance().remaining, before);
        drop(copy);
        next.hold(Quantity::Memory, 30).unwrap();
        next.release(Quantity::Memory, 60);
        assert_eq!(state(&budget), (2 * CONTROL + 40, 0));
        drop((next, other));
        assert_eq!(
            (state(&budget), budget.balance().peak_memory),
            ((0, 0), peak)
        );

        let below = Amounts::UNBOUNDED.with(Quantity::Memory, CONTROL - 1);
        assert!(Budget::open(100, below, 0).is_err());
    }

    /// INVARIANT: a handover ends ownership even while the first lease
    /// lives. A second lease carrying nothing returns those bytes once.
    /// Releasing the original hold cannot give them back again.
    #[test]
    fn a_live_lease_gives_up_the_bytes_it_hands_over() {
        let quantities = Amounts::UNBOUNDED.with(Quantity::Memory, 3 * CONTROL + 10);
        let budget = Budget::open(100, quantities, 0).unwrap();
        let mut first = lease(&budget, 9).unwrap();
        let mut second = lease(&budget, 9).unwrap();
        first.hold(Quantity::Memory, 10).unwrap();
        second.take_over(first.hand_over(4));
        second.hold(Quantity::Memory, 4).unwrap();
        assert!(second.hold(Quantity::Memory, 1).is_err());
        drop(first);
        assert_eq!(budget.balance().memory, 2 * CONTROL + 4);
        drop(second);
        assert_eq!(budget.balance().memory, CONTROL);
    }

    /// BOUNDARY: a hold outside the leases that no budget can count is
    /// refused, and the budget stays as it was. A refused copy leaves
    /// the original charged in full. A lease then holds what the
    /// ceiling leaves and not one byte more, and it hands over at most what
    /// it holds. A statement that wrapped, or that gave back more than it
    /// added, would leave the budget with room it does not have.
    #[test]
    fn what_outlives_a_lease_is_counted_exactly_at_every_size() {
        let budget = Budget::open(100, Amounts::UNBOUNDED, 0).unwrap();
        let state = |budget: &Budget| (budget.balance().memory, budget.balance().retained);
        assert!(budget.retain(u64::MAX).is_err());
        let huge = Carried {
            held: Amounts::default().with(Quantity::Memory, u64::MAX),
            ..Carried::default()
        };
        let refused = budget.grant(1, huge, &Cancellation::new()).unwrap_err();
        assert_eq!(refused.quantity(), Some(Quantity::Memory));
        assert_eq!(state(&budget), (CONTROL, 0));
        let one = budget.retain(1).unwrap();
        assert!(budget.retain(ADDRESSABLE - CONTROL).is_err());
        assert_eq!(state(&budget), (CONTROL + 1, 1));
        drop(one);
        let half = ADDRESSABLE - CONTROL;
        let most = budget.retain(half).unwrap();
        let before = budget.balance();
        let stop = most.try_clone().unwrap_err();
        assert_eq!(stop.quantity(), Some(Quantity::Memory));
        assert_eq!(budget.balance(), before);
        assert_eq!(state(&budget), (ADDRESSABLE, half));
        assert_eq!(
            lease(&budget, 1).unwrap_err().quantity(),
            Some(Quantity::Memory)
        );
        drop(most);
        assert_eq!(state(&budget), (CONTROL, 0));

        let quantities = Amounts::UNBOUNDED.with(Quantity::Memory, 2 * CONTROL + 10);
        let budget = Budget::open(100, quantities, 0).unwrap();
        assert!(budget.retain(u64::MAX).is_err());
        let mut lease = lease(&budget, 9).unwrap();
        assert!(lease.hold(Quantity::Memory, 11).is_err());
        lease.hold(Quantity::Memory, 10).unwrap();
        let kept = lease.hand_over(u64::MAX);
        assert_eq!(kept.bytes(), CONTROL + 10);
        drop(lease);
        assert_eq!(state(&budget), (2 * CONTROL + 10, CONTROL + 10));
        drop(kept);
        assert_eq!(state(&budget), (CONTROL, 0));
    }
}
