// SPDX-FileCopyrightText: 2026 Blackcat Informatics® Inc.
// SPDX-License-Identifier: MIT OR Apache-2.0 OR MulanPSL-2.0

//! The work of an attempt and the reasons it stops.

use core::fmt;

use entailkit_core::{Account, Bound, Quantity};
use thin_rust_error::StructuredError;

/// The work an attempt consumed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Work {
    /// The steps taken. A step is one term node, one row or one list entry
    /// read or built, or one line of 64 bytes of stored rows read or
    /// written.
    pub steps: u64,
}

/// What a reservation of steps pays for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Charge {
    /// Checking a request before its attempt runs.
    Admission,
    /// Listing and reading rules, claims, constants and selected scopes,
    /// giving the rules the ids of their constants, and ranking the positions
    /// of rules with existential variables.
    Reading,
    /// Moving held facts to another selection of scopes, with the sorted
    /// runs the move rebuilds.
    Maintenance,
    /// Deriving facts, with the sorted runs that index them.
    Search,
    /// Building evidence from the facts.
    Evidence,
    /// Checking evidence against the admitted inputs.
    Checking,
    /// Delivering a result and the evidence it carries.
    Output,
    /// Stating that an operation stopped at a ceiling or was cancelled.
    Stop,
}

impl Charge {
    /// Every charge, in the order of the declaration.
    pub const ALL: [Self; 8] = [
        Self::Admission,
        Self::Reading,
        Self::Maintenance,
        Self::Search,
        Self::Evidence,
        Self::Checking,
        Self::Output,
        Self::Stop,
    ];
}

/// The steps an operation took, by what they paid for.
///
/// A step is a unit of computing effort and nothing else. The price of an
/// observation and a premise that a proof consumes are other quantities in
/// other units, and no field here counts either.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Spend {
    /// The steps charged to [`Charge::Admission`].
    pub admission: u64,
    /// The steps charged to [`Charge::Reading`].
    pub reading: u64,
    /// The steps charged to [`Charge::Maintenance`].
    pub maintenance: u64,
    /// The steps charged to [`Charge::Search`].
    pub search: u64,
    /// The steps charged to [`Charge::Evidence`].
    pub evidence: u64,
    /// The steps charged to [`Charge::Checking`].
    pub checking: u64,
    /// The steps charged to [`Charge::Output`].
    pub output: u64,
    /// The steps charged to [`Charge::Stop`].
    pub stop: u64,
}

impl Spend {
    /// The steps of one charge.
    #[must_use]
    pub const fn of(&self, charge: Charge) -> u64 {
        match charge {
            Charge::Admission => self.admission,
            Charge::Reading => self.reading,
            Charge::Maintenance => self.maintenance,
            Charge::Search => self.search,
            Charge::Evidence => self.evidence,
            Charge::Checking => self.checking,
            Charge::Output => self.output,
            Charge::Stop => self.stop,
        }
    }

    /// Adds steps to one charge.
    pub const fn add(&mut self, charge: Charge, steps: u64) {
        let field = match charge {
            Charge::Admission => &mut self.admission,
            Charge::Reading => &mut self.reading,
            Charge::Maintenance => &mut self.maintenance,
            Charge::Search => &mut self.search,
            Charge::Evidence => &mut self.evidence,
            Charge::Checking => &mut self.checking,
            Charge::Output => &mut self.output,
            Charge::Stop => &mut self.stop,
        };
        *field = field.saturating_add(steps);
    }

    /// The steps of every charge together.
    #[must_use]
    pub fn total(&self) -> u64 {
        let steps = Charge::ALL.iter().map(|&charge| self.of(charge));
        steps.fold(0, u64::saturating_add)
    }

    /// The work of evaluation and checking: every charge but admission,
    /// output and the stop, which only an investigation makes.
    #[must_use]
    pub const fn work(&self) -> Work {
        let read = self.reading.saturating_add(self.maintenance);
        let found = self.search.saturating_add(self.evidence);
        Work {
            steps: read.saturating_add(found).saturating_add(self.checking),
        }
    }
}

/// Why an operation stopped before it finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    /// A reservation would pass a ceiling: that of the steps or that of a
    /// [`Quantity`]. The bound names the ceiling and the total the
    /// reservation asked for.
    BudgetExhausted(Bound),
    /// The host cancelled the attempt.
    Cancelled,
}

impl Stop {
    /// The quantity whose ceiling stopped the operation, or `None` for the
    /// step ceiling and for a cancellation.
    #[must_use]
    pub fn quantity(&self) -> Option<Quantity> {
        let Self::BudgetExhausted(bound) = self else {
            return None;
        };
        let mut quantities = Quantity::ALL.into_iter();
        quantities.find(|quantity| quantity.name() == bound.name)
    }
}

impl fmt::Display for Stop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BudgetExhausted(bound) => write!(formatter, "budget exhausted ({bound})"),
            Self::Cancelled => formatter.write_str("cancelled"),
        }
    }
}

impl core::error::Error for Stop {}

impl StructuredError for Stop {
    thin_rust_error::error_visit! {
        BudgetExhausted(bound) => "stop-budget-exhausted" { "bound" => Record(bound) },
        Cancelled => "stop-cancelled" {},
    }
}

/// The account an operation charges its work to.
pub trait Meter {
    /// Reserves steps before they are taken.
    ///
    /// # Errors
    ///
    /// Returns the [`Stop`] that ends the operation. A refused reservation
    /// consumes nothing.
    fn reserve(&mut self, steps: u64) -> Result<(), Stop>;

    /// Holds an amount of a quantity before the operation grows by it.
    ///
    /// # Errors
    ///
    /// Returns the [`Stop`] that ends the operation. A refused amount is not
    /// held. As for [`Account::hold`], every implementation must refuse
    /// memory beyond [`entailkit_core::ADDRESSABLE`] even without a ceiling.
    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Stop>;

    /// Gives back an amount that the operation holds and no longer needs.
    fn release(&mut self, quantity: Quantity, amount: u64);

    /// States what the reservations that follow pay for. It holds until
    /// the next call. An account that keeps no charges apart ignores it.
    fn attribute(&mut self, _charge: Charge) {}

    /// States that an operation applied a step to the state it keeps, so
    /// a later operation does not repeat the reservations made so far. An
    /// account that tells no repeated work apart ignores it.
    fn applied(&mut self) {}
}

impl Account for dyn Meter + '_ {
    type Stop = Stop;

    fn spend(&mut self, steps: u64) -> Result<(), Stop> {
        self.reserve(steps)
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Stop> {
        Meter::hold(self, quantity, amount)
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        Meter::release(self, quantity, amount);
    }
}

/// The account of work beside the operation that asks for it.
///
/// The steps go to the account of the operation, under the charge it has
/// stated. What the work states of its own charges and of the steps it
/// applies is dropped, because the operation keeps no state of it.
pub struct Aside<'a>(&'a mut dyn Meter);

impl<'a> Aside<'a> {
    /// Opens an account beside another.
    pub fn new(meter: &'a mut dyn Meter) -> Self {
        Self(meter)
    }
}

impl fmt::Debug for Aside<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Aside").finish_non_exhaustive()
    }
}

impl Meter for Aside<'_> {
    fn reserve(&mut self, steps: u64) -> Result<(), Stop> {
        self.0.reserve(steps)
    }

    fn hold(&mut self, quantity: Quantity, amount: u64) -> Result<(), Stop> {
        self.0.hold(quantity, amount)
    }

    fn release(&mut self, quantity: Quantity, amount: u64) {
        self.0.release(quantity, amount);
    }
}
